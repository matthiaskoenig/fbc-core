//! Flux balance analysis.

use fbc_core_algorithms::{Status, fba, fba_all};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn from_str(text: &str) -> FbcModel {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text).unwrap().model).unwrap()
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string(MODEL).unwrap())
}

/// `e_coli_core` with a second objective, as `fbc_curation`'s conftest builds it.
fn two_objective() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        "</fbc:listOfObjectives>",
        r#"<fbc:objective fbc:id="obj_acetate" fbc:type="maximize">
        <fbc:listOfFluxObjectives>
          <fbc:fluxObjective fbc:reaction="R_EX_ac_e" fbc:coefficient="1"/>
        </fbc:listOfFluxObjectives>
      </fbc:objective>
    </fbc:listOfObjectives>"#,
    );
    from_str(&text)
}

/// `e_coli_core` with `R_ATPM` held at 500 or above, which no flux satisfies.
fn atpm_500() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        r#"<parameter id="R_ATPM_lower_bound" value="8.39""#,
        r#"<parameter id="R_ATPM_lower_bound" value="500""#,
    );
    from_str(&text)
}

#[test]
fn the_wild_type_objective_matches_cobrapy() {
    let m = ecoli();
    let r = fba(&m, m.active_objective);
    assert_eq!(r.objective_id, "obj");
    assert_eq!(r.status, Status::Optimal);
    assert!((r.value.unwrap() - 0.8739215069684303).abs() < 1e-9);
    assert_eq!(r.fluxes.len(), m.reactions.len());
}

#[test]
fn every_objective_of_a_two_objective_model_is_reported() {
    let m = two_objective();
    let rs = fba_all(&m);
    assert_eq!(rs.len(), 2);
    assert_eq!(
        rs.iter()
            .map(|r| r.objective_id.as_str())
            .collect::<Vec<_>>(),
        ["obj", "obj_acetate"]
    );
    assert!(rs.iter().all(|r| r.status == Status::Optimal));
    assert!((rs[0].value.unwrap() - 0.8739215069684303).abs() < 1e-9);
    assert!(rs[1].value.unwrap() > 0.0);
    assert!((rs[0].value.unwrap() - rs[1].value.unwrap()).abs() > 1e-6);
}

#[test]
fn an_infeasible_model_reports_infeasible_with_no_value() {
    let m = atpm_500();
    let r = fba(&m, m.active_objective);
    assert_eq!(r.status, Status::Infeasible);
    assert!(r.value.is_none());
    assert!(r.fluxes.is_empty());
}

#[test]
fn an_objective_with_every_coefficient_zero_is_optimal_at_zero() {
    // nothing to push: the problem is a feasibility question, and zero is the answer
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        r#"<fbc:fluxObjective fbc:reaction="R_BIOMASS_Ecoli_core_w_GAM" fbc:coefficient="1"/>"#,
        r#"<fbc:fluxObjective fbc:reaction="R_BIOMASS_Ecoli_core_w_GAM" fbc:coefficient="0"/>"#,
    );
    let m = from_str(&text);
    let r = fba(&m, m.active_objective);
    assert_eq!(r.status, Status::Optimal);
    assert_eq!(r.value, Some(0.0));
}

#[test]
fn a_minimised_objective_reaches_its_minimum() {
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        r#"fbc:id="obj" fbc:type="maximize""#,
        r#"fbc:id="obj" fbc:type="minimize""#,
    );
    let m = from_str(&text);
    assert!(!m.objectives[m.active_objective].maximize);
    let r = fba(&m, m.active_objective);
    assert_eq!(r.status, Status::Optimal);
    assert!(r.value.unwrap() <= 0.0 + 1e-9);
}
