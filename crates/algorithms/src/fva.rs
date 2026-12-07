//! Flux variability analysis: how far each flux can move while the objective stays at its
//! optimum, or at a fraction of it.

use fbc_core_lp::{Lp, Mode, Status, Want};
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
/// every flux is measured on the optimal face rather than anywhere in the feasible set. Every
/// re-solve is warm started from the basis of **that first solve**, not from the one before it:
/// chaining the basis along the loop was measured slower (5.81 ms against 4.68 ms for the ten
/// reactions of the benchmark), because each direction moves away from the optimum and back
/// again, so the optimum's basis is the better start for all of them.
///
/// `fraction_of_optimum` is a fraction of the optimum **as a signed number**, which is what
/// cobrapy does, and it is only a relaxation when the optimum has the sign the sense implies -
/// positive for a maximised objective, negative for a minimised one. A maximised objective
/// whose optimum is negative gets a *tighter* constraint from a fraction below one, which can
/// make every row infeasible; FROG itself always asks for 1.0. See
/// `a_negative_optimum_is_tightened_by_a_fraction_below_one`, which pins this, and do not
/// "fix" it without checking cobrapy first: the comparison against cobrapy is the point.
pub fn fva(
    model: &FbcModel,
    objective: usize,
    fraction_of_optimum: f64,
    reactions: &[usize],
) -> Vec<FvaRow> {
    fva_with(
        model,
        objective,
        fraction_of_optimum,
        reactions,
        Mode::Float,
    )
}

/// Flux variability in the given arithmetic. See [`fva`] for everything else it does.
pub fn fva_with(
    model: &FbcModel,
    objective: usize,
    fraction_of_optimum: f64,
    reactions: &[usize],
    mode: Mode,
) -> Vec<FvaRow> {
    let o = &model.objectives[objective];
    let mut lp = Lp::new(model);
    lp.set_objective(&o.terms, o.maximize);
    let optimum = lp.solve_with(mode, None, Want::EVERYTHING);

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
    // above when it is minimised, since a fraction of a minimum is a weaker upper bound.
    //
    // The bound is rounded one step TOWARDS feasibility. A constraint bound is an f64, but the
    // true optimum of a rational program generally is not one: `z` is the nearest f64 to it and
    // can therefore lie just above it. Asking for `objective >= z` would then demand more than
    // the program can attain, which an exact solve reports - correctly - as infeasible, and
    // which a float solve only survives on its feasibility tolerance. One step down for a
    // maximised objective, and up for a minimised one, cannot exclude the true optimum and
    // widens the face by at most one unit in the last place.
    let target = fraction_of_optimum * z;
    let bounds = if o.maximize {
        (target.next_down(), f64::INFINITY)
    } else {
        (f64::NEG_INFINITY, target.next_up())
    };
    lp.hold_objective(&o.terms, bounds);

    // One reaction's row. Nothing here reads or writes anything outside the program it is
    // given, which is what lets the rows be computed in any order, or at once.
    let row = |lp: &mut Lp, &i: &usize| {
        lp.set_objective(&[(i, 1.0)], false);
        let min = lp.solve_with(mode, basis.as_ref(), Want::OPTIMUM);
        lp.set_objective(&[(i, 1.0)], true);
        let max = lp.solve_with(mode, basis.as_ref(), Want::OPTIMUM);
        FvaRow {
            reaction: model.reactions[i].clone(),
            flux: Some(optimum.fluxes[i]),
            status: row_status(&min.status, &max.status),
            minimum: min.objective,
            maximum: max.objective,
        }
    };

    let rows = crate::parallel::map_rows(&mut lp, reactions, row);

    // Release the held row: it cannot be removed, only relaxed. Today this is belt and braces,
    // since the program is built in this function and dropped on return, so nothing can observe
    // it - the guard that can is a_held_objective_row_is_released_by_relaxing_it of
    // crates/lp. It becomes load-bearing the moment a caller passes a program in, which is what
    // sharing one warm program across algorithms would mean; whoever does that must test it.
    lp.hold_objective(&o.terms, (f64::NEG_INFINITY, f64::INFINITY));
    rows
}
