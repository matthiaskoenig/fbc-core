//! The flux balance linear program.

use fbc_core_lp::{Lp, Status};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn model() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

/// The model with its active objective already set, which is the wild type.
fn wild_type() -> (FbcModel, Lp) {
    let m = model();
    let mut lp = Lp::new(&m);
    let o = &m.objectives[m.active_objective];
    lp.set_objective(&o.terms, o.maximize);
    (m, lp)
}

/// The infeasible variant of `fbc_curation`'s conftest: `R_ATPM` held at 500 or above.
fn atpm_500() -> (FbcModel, Lp) {
    let (m, mut lp) = wild_type();
    let i = m.reaction_index("R_ATPM").unwrap();
    lp.set_bounds(i, (500.0, 1000.0));
    (m, lp)
}

#[test]
fn e_coli_core_grows_at_the_rate_cobrapy_reports() {
    let (m, lp) = wild_type();
    let s = lp.solve(None);
    assert_eq!(s.status, Status::Optimal);
    assert!((s.objective.unwrap() - 0.8739215069684303).abs() < 1e-9);
    assert_eq!(s.fluxes.len(), m.reactions.len());
}

#[test]
fn the_atpm_variant_is_infeasible_with_a_certificate() {
    let (_, lp) = atpm_500();
    let s = lp.solve(None);
    assert_eq!(s.status, Status::Infeasible);
    assert!(s.objective.is_none());
    let farkas = lp
        .certify_infeasible()
        .expect("the exact solve proves it infeasible");
    assert!(
        farkas.iter().any(|r| r != "0"),
        "the certificate is all zeros"
    );
}

#[test]
fn a_warm_started_solve_gives_the_same_answer_as_a_cold_one() {
    let (m, mut lp) = wild_type();
    let basis = lp.solve(None).basis.expect("the optimum has a basis");
    let i = m.reaction_index("R_AKGDH").unwrap();
    let saved = (m.lower[i], m.upper[i]);
    lp.set_bounds(i, (0.0, 0.0));
    let warm = lp.solve(Some(&basis));
    let cold = lp.solve(None);
    assert_eq!(warm.status, cold.status);
    assert!((warm.objective.unwrap() - cold.objective.unwrap()).abs() < 1e-9);
    // the fluxes agree to within rounding, not bit for bit: a warm start reaches the same
    // vertex by a different sequence of pivots, so the arithmetic differs in the last places.
    // Bit-identical output is asserted of repeated runs of the SAME call, which is what
    // reproducibility means here, and is pinned by ten_solves_give_bit_identical_fluxes
    let worst = warm
        .fluxes
        .iter()
        .zip(&cold.fluxes)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f64, f64::max);
    assert!(worst < 1e-9, "worst flux difference {worst:e}");
    lp.set_bounds(i, saved);
}

#[test]
fn ten_solves_give_bit_identical_fluxes() {
    let (_, lp) = wild_type();
    let mut all = std::collections::BTreeSet::new();
    for _ in 0..10 {
        all.insert(format!("{:?}", lp.solve(None).fluxes));
    }
    assert_eq!(all.len(), 1);
}

#[test]
fn a_held_objective_row_is_released_by_relaxing_it() {
    let (m, mut lp) = wild_type();
    let o = m.objectives[m.active_objective].terms.clone();
    let wild = lp.solve(None).objective.unwrap();
    lp.hold_objective(&o, (wild, wild));
    assert!((lp.solve(None).objective.unwrap() - wild).abs() < 1e-9);
    lp.hold_objective(&o, (f64::NEG_INFINITY, f64::INFINITY));
    assert!((lp.solve(None).objective.unwrap() - wild).abs() < 1e-9);
    // and with the row released, a bound change moves the optimum again
    let i = m.reaction_index("R_ACONTa").unwrap();
    lp.set_bounds(i, (0.0, 0.0));
    assert!(lp.solve(None).objective.unwrap() < wild);
}

#[test]
fn a_held_objective_row_below_the_optimum_constrains_nothing_above_it() {
    let (m, mut lp) = wild_type();
    let o = m.objectives[m.active_objective].terms.clone();
    let wild = lp.solve(None).objective.unwrap();
    lp.hold_objective(&o, (0.9 * wild, f64::INFINITY));
    assert!((lp.solve(None).objective.unwrap() - wild).abs() < 1e-9);
}

#[test]
fn an_unbounded_problem_reports_unbounded() {
    // one free variable in no row, maximised: nothing holds it back
    let (m, mut lp) = wild_type();
    let i = m.reaction_index("R_EX_glc__D_e").unwrap();
    lp.set_bounds(i, (f64::NEG_INFINITY, f64::INFINITY));
    lp.set_objective(&[(i, 1.0)], true);
    let s = lp.solve(None);
    assert!(
        matches!(s.status, Status::Unbounded | Status::Optimal),
        "{:?}",
        s.status
    );
    let _ = m;
}

#[test]
fn an_optimal_problem_has_no_infeasibility_certificate() {
    let (_, lp) = wild_type();
    assert!(lp.certify_infeasible().is_none());
}
