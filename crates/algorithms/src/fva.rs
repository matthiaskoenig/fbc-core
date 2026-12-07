//! Flux variability analysis: how far each flux can move while the objective stays at its
//! optimum, or at a fraction of it.

use fbc_core_lp::{Lp, Status};
use fbc_core_model::FbcModel;

/// One reaction's row of the analysis.
#[derive(Debug, Clone)]
pub struct FvaRow {
    /// The reaction.
    pub reaction: String,
    /// Its flux in the optimal solution of the objective, which is the reference the
    /// specification asks to report. `None` when the objective itself did not solve.
    pub flux: Option<f64>,
    /// The status of the row: optimal when either direction solved.
    pub status: Status,
    /// The least flux it can carry, or `None` when that direction did not solve.
    pub minimum: Option<f64>,
    /// The greatest flux it can carry, or `None` when that direction did not solve.
    pub maximum: Option<f64>,
}

/// The status of a row from the statuses of its two directions.
///
/// This is the specification's compound termination rule: a failed direction is a missing value
/// for that direction only, and the row is optimal if either one solved. Both backends of
/// `fbc_curation` had this wrong until issue #110.
pub fn row_status(minimum: &Status, maximum: &Status) -> Status {
    if *minimum == Status::Optimal || *maximum == Status::Optimal {
        Status::Optimal
    } else {
        Status::Infeasible
    }
}

/// Analyses the given reactions of one objective.
///
/// The objective is solved first and then held at `fraction_of_optimum` of its optimum, so that
/// every flux is measured on the optimal face rather than anywhere in the feasible set. Each
/// re-solve is warm started from the basis of the one before, which is what makes the loop
/// affordable.
pub fn fva(
    model: &FbcModel,
    objective: usize,
    fraction_of_optimum: f64,
    reactions: &[usize],
) -> Vec<FvaRow> {
    let o = &model.objectives[objective];
    let mut lp = Lp::new(model);
    lp.set_objective(&o.terms, o.maximize);
    let optimum = lp.solve(None);

    let Some(z) = optimum.objective else {
        // the objective did not solve, so there is no face to measure on
        return reactions
            .iter()
            .map(|&i| FvaRow {
                reaction: model.reactions[i].clone(),
                flux: None,
                status: optimum.status.clone(),
                minimum: None,
                maximum: None,
            })
            .collect();
    };
    let basis = optimum.basis;

    // hold the objective at a fraction of its optimum: from below when it is maximised, from
    // above when it is minimised, since a fraction of a minimum is a weaker upper bound
    let target = fraction_of_optimum * z;
    let bounds = if o.maximize {
        (target, f64::INFINITY)
    } else {
        (f64::NEG_INFINITY, target)
    };
    lp.hold_objective(&o.terms, bounds);

    let mut rows = Vec::with_capacity(reactions.len());
    for &i in reactions {
        lp.set_objective(&[(i, 1.0)], false);
        let min = lp.solve(basis.as_ref());
        lp.set_objective(&[(i, 1.0)], true);
        let max = lp.solve(basis.as_ref());
        rows.push(FvaRow {
            reaction: model.reactions[i].clone(),
            flux: Some(optimum.fluxes[i]),
            status: row_status(&min.status, &max.status),
            minimum: min.objective,
            maximum: max.objective,
        });
    }

    // release the held row: it cannot be removed, and leaving it would constrain a later call
    lp.hold_objective(&o.terms, (f64::NEG_INFINITY, f64::INFINITY));
    rows
}
