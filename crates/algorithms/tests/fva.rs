//! Flux variability analysis.

use fbc_core_algorithms::{HELD_SLACK, Status, fba, fva, held_bounds, row_status};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn from_str(text: &str) -> FbcModel {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text).unwrap().model).unwrap()
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string(MODEL).unwrap())
}

/// The model with its objective replaced, so a test can change the sense and the coefficient.
fn with_objective(kind: &str, reaction: &str, coefficient: f64) -> FbcModel {
    let text = std::fs::read_to_string(MODEL)
        .unwrap()
        .replace(
            r#"fbc:id="obj" fbc:type="maximize""#,
            &format!(r#"fbc:id="obj" fbc:type="{kind}""#),
        )
        .replace(
            r#"<fbc:fluxObjective fbc:reaction="R_BIOMASS_Ecoli_core_w_GAM" fbc:coefficient="1"/>"#,
            &format!(
                r#"<fbc:fluxObjective fbc:reaction="{reaction}" fbc:coefficient="{coefficient}"/>"#
            ),
        );
    from_str(&text)
}

fn atpm_500() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        r#"<parameter id="R_ATPM_lower_bound" value="8.39""#,
        r#"<parameter id="R_ATPM_lower_bound" value="500""#,
    );
    from_str(&text)
}

/// The first ten reactions by sorted identifier: the subset of the benchmark.
fn subset(m: &FbcModel) -> Vec<usize> {
    let mut ids: Vec<&String> = m.reactions.iter().collect();
    ids.sort();
    ids.iter()
        .take(10)
        .map(|id| m.reaction_index(id).unwrap())
        .collect()
}

#[test]
fn the_reference_flux_is_the_flux_in_the_optimal_solution() {
    // what the specification asks for, and what cobrapy and cameo both got wrong until #110
    let m = ecoli();
    let i = m.reaction_index("R_PGI").unwrap();
    let rows = fva(&m, m.active_objective, 1.0, &[i]);
    let wild = fba(&m, m.active_objective);
    assert_eq!(rows[0].reaction, "R_PGI");
    assert_eq!(rows[0].flux, Some(wild.fluxes[i]));
}

#[test]
fn the_first_ten_reactions_match_cobrapy() {
    // cobrapy 0.29.1 with GLPK, fraction_of_optimum 1.0, within the FROG tolerance of 1e-6.
    // The interval of each of these is a point, and cobrapy's own minimum and maximum differ in
    // the last places, so the comparison is against each value and not against their order
    const EXPECTED: [(&str, f64, f64); 10] = [
        ("R_ACALD", 2.2285624790621322e-14, 0.0),
        ("R_ACALDt", 7.794451761054747e-15, 0.0),
        ("R_ACKr", 6.881764868148928e-15, 0.0),
        ("R_ACONTa", 6.007249575350614, 6.0072495753502),
        ("R_ACONTb", 6.0072495753504045, 6.007249575350264),
        ("R_ACt2r", 2.239840653838842e-14, 0.0),
        ("R_ADK1", 0.0, -7.660255036128871e-14),
        ("R_AKGDH", 5.064375661483984, 5.0643756614820665),
        ("R_AKGt2r", 6.64508885775703e-15, 0.0),
        ("R_ALCD2x", 1.2347003813122852e-15, 0.0),
    ];
    let m = ecoli();
    let rows = fva(&m, m.active_objective, 1.0, &subset(&m));
    assert_eq!(rows.len(), 10);
    for (row, (id, min, max)) in rows.iter().zip(EXPECTED) {
        assert_eq!(row.reaction, id);
        assert_eq!(row.status, Status::Optimal);
        assert!(
            (row.minimum.unwrap() - min).abs() < 1e-6,
            "{id} minimum {:?}",
            row.minimum
        );
        assert!(
            (row.maximum.unwrap() - max).abs() < 1e-6,
            "{id} maximum {:?}",
            row.maximum
        );
    }
}

#[test]
fn a_minimised_objective_is_held_from_above() {
    // for a minimised objective, fraction_of_optimum bounds the objective row ABOVE at
    // fraction * z, not below. Minimising glucose uptake reaches -10, so 0.9 of the optimum is
    // -9 and the held row is `z <= -9`; written instead as maximising its negation the optimum
    // is +10 and the row is `-z >= 9`, which is the same set. The two must give the same
    // intervals, and they do not if the sign is wrong
    let minimised = with_objective("minimize", "R_EX_glc__D_e", 1.0);
    let negated = with_objective("maximize", "R_EX_glc__D_e", -1.0);
    assert!((fba(&minimised, 0).value.unwrap() + 10.0).abs() < 1e-9);
    assert!((fba(&negated, 0).value.unwrap() - 10.0).abs() < 1e-9);

    let reactions = subset(&minimised);
    let a = fva(&minimised, 0, 0.9, &reactions);
    let b = fva(&negated, 0, 0.9, &reactions);
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.reaction, y.reaction);
        assert!(
            (x.minimum.unwrap() - y.minimum.unwrap()).abs() < 1e-6
                && (x.maximum.unwrap() - y.maximum.unwrap()).abs() < 1e-6,
            "{}: minimised {:?} {:?} against negated {:?} {:?}",
            x.reaction,
            x.minimum,
            x.maximum,
            y.minimum,
            y.maximum
        );
    }
}

#[test]
fn a_fraction_below_one_widens_the_interval() {
    let m = ecoli();
    let i = m.reaction_index("R_ACONTa").unwrap();
    let tight = &fva(&m, m.active_objective, 1.0, &[i])[0];
    let loose = &fva(&m, m.active_objective, 0.9, &[i])[0];
    assert!(loose.minimum.unwrap() <= tight.minimum.unwrap() + 1e-9);
    assert!(loose.maximum.unwrap() >= tight.maximum.unwrap() - 1e-9);
    assert!(loose.maximum.unwrap() - loose.minimum.unwrap() > 1e-6);
}

#[test]
fn a_row_is_optimal_when_either_direction_solved() {
    // the compound termination status rule of the specification: a failed direction is a missing
    // value for that direction only, and getting this wrong in both backends is what #110 fixed
    assert_eq!(
        row_status(&Status::Optimal, &Status::Optimal),
        Status::Optimal
    );
    assert_eq!(
        row_status(&Status::Optimal, &Status::Infeasible),
        Status::Optimal
    );
    assert_eq!(
        row_status(&Status::Infeasible, &Status::Optimal),
        Status::Optimal
    );
    assert_eq!(
        row_status(&Status::Infeasible, &Status::Infeasible),
        Status::Infeasible
    );
    assert_eq!(
        row_status(&Status::Other("limit".into()), &Status::Unbounded),
        Status::Infeasible
    );
}

#[test]
fn every_row_is_infeasible_when_the_model_is() {
    let m = atpm_500();
    let rows = fva(&m, m.active_objective, 1.0, &[0]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, Status::Infeasible);
    assert!(rows[0].minimum.is_none() && rows[0].maximum.is_none() && rows[0].flux.is_none());
}

#[test]
fn a_negative_optimum_is_tightened_by_a_fraction_below_one() {
    // `fraction_of_optimum` multiplies the optimum as a signed number, which is what cobrapy
    // does. Maximising -R_ATPM has the optimum -8.39, so 0.9 of it is -7.551 and the held row
    // becomes -ATPM >= -7.551, that is ATPM <= 7.551 - which contradicts the model's own
    // ATPM >= 8.39 and leaves nothing feasible. A fraction below one is a relaxation only when
    // the optimum has the sign the sense implies. FROG always asks for 1.0.
    //
    // This pins the behaviour rather than endorsing it: changing it would diverge from cobrapy,
    // and agreeing with cobrapy is what this engine is for
    let m = with_objective("maximize", "R_ATPM", -1.0);
    assert!((fba(&m, 0).value.unwrap() + 8.39).abs() < 1e-9);
    let i = m.reaction_index("R_ACONTa").unwrap();

    let tight = fva(&m, 0, 1.0, &[i]);
    assert_eq!(tight[0].status, Status::Optimal);
    assert!(tight[0].minimum.is_some() && tight[0].maximum.is_some());

    let loosened = fva(&m, 0, 0.9, &[i]);
    assert_eq!(loosened[0].status, Status::Infeasible);
    assert!(loosened[0].minimum.is_none() && loosened[0].maximum.is_none());
}

#[test]
fn the_held_face_is_thick_enough_for_the_float_solver_to_stand_on() {
    // one unit in the last place is nine orders of magnitude thinner than the tolerance the
    // float solver judges feasibility to, which leaves its dual ratio test nothing to pivot on
    let z = 0.8739215069684305;
    let (lower, upper) = held_bounds(z, true);
    assert_eq!(upper, f64::INFINITY);
    assert!(
        lower <= z - HELD_SLACK,
        "the face is thinner than the slack it is given: {lower}"
    );
    assert!(
        lower >= z - HELD_SLACK * (1.0 + z.abs()),
        "the face is thicker than the slack it is given: {lower}"
    );
    assert!(
        z - lower > 1e5 * (z - z.next_down()),
        "the face is of the order of the last place, which is what it cannot be: {lower}"
    );
}

#[test]
fn a_minimised_objective_is_held_from_above_by_the_same_slack() {
    let z = -12.5;
    let (lower, upper) = held_bounds(z, false);
    assert_eq!(lower, f64::NEG_INFINITY);
    assert_eq!(upper, z + z.abs() * HELD_SLACK);
}

#[test]
fn the_face_is_thicker_than_the_bound_it_was_given() {
    // the face is part of the question the table answers, so it has to be a face in both
    // directions and for any optimum, never the bound itself
    for z in [0.8739215069684305, -12.5, 0.0, 1e-12, 1e30, -1e30] {
        let (lower, upper) = held_bounds(z, true);
        assert!(lower < z, "maximised {z} kept its own bound {lower}");
        assert_eq!(upper, f64::INFINITY);
        let (lower, upper) = held_bounds(z, false);
        assert!(upper > z, "minimised {z} kept its own bound {upper}");
        assert_eq!(lower, f64::NEG_INFINITY);
    }
}

#[test]
fn an_objective_of_zero_still_gets_a_face_to_stand_on() {
    // the slack is relative, and relative to zero is zero, so it carries an absolute floor
    let (lower, _) = held_bounds(0.0, true);
    assert_eq!(lower, -HELD_SLACK);
    let (_, upper) = held_bounds(0.0, false);
    assert_eq!(upper, HELD_SLACK);
}

#[test]
fn every_row_of_a_feasible_model_solves_in_both_directions() {
    // a subproblem on the held face cannot be infeasible, because the optimum itself lies on
    // that face; one that says otherwise is a solver that could not stand on the face
    let m = ecoli();
    let all: Vec<usize> = (0..m.reactions.len()).collect();
    let rows = fva(&m, m.active_objective, 1.0, &all);
    for row in &rows {
        assert_eq!(row.status, Status::Optimal, "{}", row.reaction);
        let (min, max) = (row.minimum.unwrap(), row.maximum.unwrap());
        assert!(min <= max + 1e-9, "{} has {min} above {max}", row.reaction);
    }
}
