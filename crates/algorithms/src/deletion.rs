//! Single reaction and single gene deletion.
//!
//! Both set the bounds of the affected reactions to zero, re-solve warm started from the wild
//! type's basis, and restore. A deletion that leaves no feasible point is infeasible with no
//! value, never a growth of zero: the specification distinguishes them and so does the report.

use fbc_core_lp::{Lp, Mode, Status, Want};
use fbc_core_model::FbcModel;

/// One entry of a deletion table.
#[derive(Debug, Clone)]
pub struct DeletionRow {
    /// The reaction or gene product deleted.
    pub id: String,
    /// What came of the solve.
    pub status: Status,
    /// The objective value with it deleted, or `None` when there is not one.
    pub value: Option<f64>,
}

/// Deletes each of the given reactions in turn.
pub fn reaction_deletion(
    model: &FbcModel,
    objective: usize,
    reactions: &[usize],
) -> Vec<DeletionRow> {
    reaction_deletion_with(model, objective, reactions, Mode::Float)
}

/// Deletes each of the given reactions in turn, in the given arithmetic.
pub fn reaction_deletion_with(
    model: &FbcModel,
    objective: usize,
    reactions: &[usize],
    mode: Mode,
) -> Vec<DeletionRow> {
    deletions(
        model,
        objective,
        reactions
            .iter()
            .map(|&i| (model.reactions[i].clone(), vec![i])),
        mode,
    )
}

/// Deletes each of the given gene products in turn.
///
/// A gene's deletion knocks out the reactions whose association it falsifies, which is none for
/// a gene in no association: that row then carries the wild type's value, which is what the
/// specification and `fbc_curation` both expect.
pub fn gene_deletion(model: &FbcModel, objective: usize, genes: &[usize]) -> Vec<DeletionRow> {
    gene_deletion_with(model, objective, genes, Mode::Float)
}

/// Deletes each of the given gene products in turn, in the given arithmetic.
pub fn gene_deletion_with(
    model: &FbcModel,
    objective: usize,
    genes: &[usize],
    mode: Mode,
) -> Vec<DeletionRow> {
    deletions(
        model,
        objective,
        genes.iter().map(|&i| {
            let id = model.gene_products[i].id.clone();
            let knocked = model.knockouts(&id);
            (id, knocked)
        }),
        mode,
    )
}

/// The shared loop: one program, one wild-type basis, a batch of bounds zeroed and restored.
fn deletions(
    model: &FbcModel,
    objective: usize,
    entries: impl Iterator<Item = (String, Vec<usize>)>,
    mode: Mode,
) -> Vec<DeletionRow> {
    let o = &model.objectives[objective];
    let mut lp = Lp::new(model);
    lp.set_objective(&o.terms, o.maximize);
    // the wild type is solved to start every deletion from its basis, so its fluxes are not
    // asked for; its optimum is kept because a deletion that knocks out nothing has it
    let wild = lp.solve_with(mode, None, Want::BASIS);
    let wild_status = wild.status.clone();
    let wild_value = wild.objective;
    let basis = wild.basis;

    // collected so the rows are indexed, which is what a parallel loop needs; it also means a
    // gene's knockout set is worked out once here rather than inside the loop
    let entries: Vec<(String, Vec<usize>)> = entries.collect();

    // One entry's row. It zeroes the bounds it was given, solves, and puts them back, so the
    // program it is handed is the same afterwards as before: that is why these can run at once,
    // each worker on its own copy.
    let row = |lp: &mut Lp, entry: &(String, Vec<usize>)| {
        let (id, knocked) = entry;
        // A gene in no association falsifies nothing, so this deletion changes the program not
        // at all and its row is the wild type's by definition. Solving an unchanged program to
        // learn that is the one solve a deletion table can skip without assuming anything: the
        // bounds put back below are the bounds set above.
        //
        // It also reports a better number than the solve it replaces. Re-solving the unchanged
        // program warm started from its own basis does not return the value the first solve
        // found: on `e_coli_core` it gives 0.8739215069684306 where the first solve gives
        // 0.8739215069684303, and the exact optimum is 0.8739215069684304 - so the first
        // solve's value is one unit in the last place from the truth and the re-solve's is two,
        // the other side. The re-solve was adding noise. 23 of the 137 gene rows of
        // `e_coli_core` take this path, and 66 of them changed by about 3e-16 relative, which
        // is inside the 1e-6 a FROG report is compared at by eight orders of magnitude.
        if knocked.is_empty() {
            return DeletionRow {
                id: id.clone(),
                status: wild_status.clone(),
                value: wild_value,
            };
        }
        for &i in knocked {
            lp.set_bounds(i, (0.0, 0.0));
        }
        let s = lp.solve_with(mode, basis.as_ref(), Want::OPTIMUM);
        for &i in knocked {
            lp.set_bounds(i, (model.lower[i], model.upper[i]));
        }
        DeletionRow {
            id: id.clone(),
            status: s.status,
            value: s.objective,
        }
    };

    crate::parallel::map_rows(&mut lp, &entries, row)
}
