//! Single reaction and single gene deletion.
//!
//! Both set the bounds of the affected reactions to zero, re-solve warm started from the wild
//! type's basis, and restore. A deletion that leaves no feasible point is infeasible with no
//! value, never a growth of zero: the specification distinguishes them and so does the report.

use fbc_core_lp::{Lp, Mode, Status};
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
    let basis = lp.solve_with(mode, None).basis;

    let mut rows = Vec::new();
    for (id, knocked) in entries {
        for &i in &knocked {
            lp.set_bounds(i, (0.0, 0.0));
        }
        let s = lp.solve_with(mode, basis.as_ref());
        for &i in &knocked {
            lp.set_bounds(i, (model.lower[i], model.upper[i]));
        }
        rows.push(DeletionRow {
            id,
            status: s.status,
            value: s.objective,
        });
    }
    rows
}
