//! Flux balance analysis: maximise or minimise the flux objective at steady state.

use fbc_core_lp::{Lp, Status};
use fbc_core_model::FbcModel;

/// The outcome of a flux balance analysis of one objective.
#[derive(Debug, Clone)]
pub struct FbaResult {
    /// The `fbc:id` of the objective this is the analysis of.
    pub objective_id: String,
    /// What came of the solve.
    pub status: Status,
    /// The optimal objective value, or `None` when there is not one.
    pub value: Option<f64>,
    /// The flux of every reaction, indexed like [`FbcModel::reactions`]; empty when not optimal.
    pub fluxes: Vec<f64>,
}

/// Analyses one objective of the model.
pub fn fba(model: &FbcModel, objective: usize) -> FbaResult {
    let mut lp = Lp::new(model);
    solve_objective(&mut lp, model, objective, None).0
}

/// Analyses every objective of the model, in document order.
///
/// The FROG specification asks for an entry per objective, so this is the shape a report needs.
/// One program is reused across them, each solve warm started from the basis of the one before.
pub fn fba_all(model: &FbcModel) -> Vec<FbaResult> {
    let mut lp = Lp::new(model);
    let mut basis = None;
    let mut out = Vec::with_capacity(model.objectives.len());
    for i in 0..model.objectives.len() {
        let (result, next) = solve_objective(&mut lp, model, i, basis.as_ref());
        out.push(result);
        if next.is_some() {
            basis = next;
        }
    }
    out
}

/// Sets the objective, solves, and reports; gives back the basis for the next solve.
fn solve_objective(
    lp: &mut Lp,
    model: &FbcModel,
    objective: usize,
    warm: Option<&fbc_core_lp::Basis>,
) -> (FbaResult, Option<fbc_core_lp::Basis>) {
    let o = &model.objectives[objective];
    lp.set_objective(&o.terms, o.maximize);
    let s = lp.solve(warm);
    (
        FbaResult {
            objective_id: o.id.clone(),
            status: s.status,
            value: s.objective,
            fluxes: s.fluxes,
        },
        s.basis,
    )
}
