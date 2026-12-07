//! Flux balance analysis: maximise or minimise the flux objective at steady state.

use fbc_core_lp::{Lp, Mode, Status, Want};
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
    /// The optimum as an exact fraction, in [`Mode::Exact`] only. See [`fba_with`].
    pub exact_value: Option<String>,
}

/// Analyses one objective of the model, in floating point.
pub fn fba(model: &FbcModel, objective: usize) -> FbaResult {
    fba_with(model, objective, Mode::Float)
}

/// Analyses one objective of the model in the given arithmetic.
///
/// [`Mode::Exact`] is the alternative mode: slower, and reproducible to the bit on every
/// platform. It also fills [`FbaResult::exact_value`] with the optimum as a fraction.
pub fn fba_with(model: &FbcModel, objective: usize, mode: Mode) -> FbaResult {
    let mut lp = Lp::new(model);
    solve_objective(&mut lp, model, objective, None, mode).0
}

/// Analyses every objective of the model, in document order.
///
/// The FROG specification asks for an entry per objective, so this is the shape a report needs.
/// One program is reused across them, each solve warm started from the basis of the one before.
pub fn fba_all(model: &FbcModel) -> Vec<FbaResult> {
    fba_all_with(model, Mode::Float)
}

/// Analyses every objective of the model in the given arithmetic. See [`fba_all`].
pub fn fba_all_with(model: &FbcModel, mode: Mode) -> Vec<FbaResult> {
    let mut lp = Lp::new(model);
    let mut basis = None;
    let mut out = Vec::with_capacity(model.objectives.len());
    for i in 0..model.objectives.len() {
        let (result, next) = solve_objective(&mut lp, model, i, basis.as_ref(), mode);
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
    mode: Mode,
) -> (FbaResult, Option<fbc_core_lp::Basis>) {
    let o = &model.objectives[objective];
    lp.set_objective(&o.terms, o.maximize);
    // a flux balance analysis reports the fluxes, and fba_all chains the basis along
    let s = lp.solve_with(mode, warm, Want::EVERYTHING);
    (
        FbaResult {
            objective_id: o.id.clone(),
            status: s.status,
            value: s.objective,
            fluxes: s.fluxes,
            exact_value: s.exact_objective,
        },
        s.basis,
    )
}
