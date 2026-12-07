//! The exact rational mode.

use fbc_core_lp::{Lp, Mode, Status, Want};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

fn biomass(model: &FbcModel) -> Lp {
    let mut lp = Lp::new(model);
    lp.set_objective(&model.objectives[0].terms, model.objectives[0].maximize);
    lp
}

#[test]
fn the_exact_optimum_agrees_with_the_float_optimum() {
    let model = ecoli();
    let lp = biomass(&model);
    let float = lp.solve_with(Mode::Float, None, Want::EVERYTHING);
    let exact = lp.solve_with(Mode::Exact, None, Want::EVERYTHING);
    assert_eq!(exact.status, Status::Optimal);
    assert!(
        (exact.objective.unwrap() - float.objective.unwrap()).abs() < 1e-9,
        "exact {:?} against float {:?}",
        exact.objective,
        float.objective
    );
}

#[test]
fn the_exact_mode_reports_the_optimum_as_a_fraction() {
    let model = ecoli();
    let lp = biomass(&model);
    let solved = lp.solve_with(Mode::Exact, None, Want::EVERYTHING);
    let s = solved
        .exact_objective
        .expect("the exact mode reports a rational");
    let (num, den) = s.split_once('/').expect("a fraction");
    assert!(
        !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == '-'),
        "{s}"
    );
    assert!(
        !den.is_empty() && den.chars().all(|c| c.is_ascii_digit()),
        "{s}"
    );
    // the fraction is the value: dividing it gives the float back
    let n: f64 = num.parse().unwrap();
    let d: f64 = den.parse().unwrap();
    assert!((n / d - solved.objective.unwrap()).abs() < 1e-9, "{s}");
}

#[test]
fn the_float_mode_reports_no_fraction() {
    let model = ecoli();
    let lp = biomass(&model);
    assert!(
        lp.solve_with(Mode::Float, None, Want::EVERYTHING)
            .exact_objective
            .is_none()
    );
}

#[test]
fn solve_still_means_the_float_mode() {
    // stage 2a's callers use `solve`, and it must keep meaning exactly what it meant
    let model = ecoli();
    let lp = biomass(&model);
    let plain = lp.solve(None);
    let float = lp.solve_with(Mode::Float, None, Want::EVERYTHING);
    assert_eq!(
        plain.objective.unwrap().to_bits(),
        float.objective.unwrap().to_bits()
    );
    assert!(plain.exact_objective.is_none());
}

#[test]
fn ten_exact_solves_are_bit_identical() {
    let model = ecoli();
    let lp = biomass(&model);
    let first = lp.solve_with(Mode::Exact, None, Want::EVERYTHING);
    for _ in 0..9 {
        let again = lp.solve_with(Mode::Exact, None, Want::EVERYTHING);
        assert_eq!(
            again.objective.unwrap().to_bits(),
            first.objective.unwrap().to_bits()
        );
        assert_eq!(again.exact_objective, first.exact_objective);
    }
}

#[test]
fn an_infeasible_program_is_infeasible_in_the_exact_mode_too() {
    let model = ecoli();
    let mut lp = biomass(&model);
    // the glucose exchange is what feeds the model; the float path reports Infeasible for it
    let glucose = model.reaction_index("R_EX_glc__D_e").unwrap();
    lp.set_bounds(glucose, (0.0, 0.0));
    let atpm = model.reaction_index("R_ATPM").unwrap();
    lp.set_bounds(atpm, (model.lower[atpm], model.lower[atpm]));
    assert_eq!(
        lp.solve_with(Mode::Float, None, Want::EVERYTHING).status,
        Status::Infeasible
    );
    assert_eq!(
        lp.solve_with(Mode::Exact, None, Want::EVERYTHING).status,
        Status::Infeasible
    );
}

#[test]
fn the_fraction_is_rational_arithmetic_and_not_a_float_in_disguise() {
    // a float converted to a rational has a power of two as its denominator, because that is
    // what a binary mantissa is. An exact simplex solution over the model's decimal data does
    // not: its denominator comes from the basis determinant. This is what tells the two apart,
    // and without it every other test here would pass on a float wearing a fraction's clothes
    let model = ecoli();
    let lp = biomass(&model);
    let solved = lp.solve_with(Mode::Exact, None, Want::EVERYTHING);
    let s = solved.exact_objective.unwrap();
    let den: u128 = s
        .split_once('/')
        .unwrap()
        .1
        .parse()
        .expect("a denominator that fits");
    assert!(den > 1, "{s}");
    assert!(
        !den.is_power_of_two(),
        "the denominator {den} is a power of two, so this is a float converted, not an exact solve: {s}"
    );
}
