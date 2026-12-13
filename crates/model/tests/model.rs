//! The FBC model: identifiers, resolved flux bounds and the objectives.

use fbc_core_model::{FbcModel, ModelError};

/// Reads a document and builds the model, so a test reads as one call.
fn from_str(text: &str) -> Result<FbcModel, ModelError> {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text)?.model)
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string("tests/data/e_coli_core.xml").unwrap()).unwrap()
}

/// A minimal `fbc` document: one reaction `R1` turning `A` into `B`, bounded by the parameters
/// `lb` and `ub`, maximising `R1`.
fn doc(strict: bool, parameters: &str, reaction_attrs: &str, objectives: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core"
      xmlns:fbc="http://www.sbml.org/sbml/level3/version1/fbc/version2"
      level="3" version="1" fbc:required="false">
  <model id="m" fbc:strict="{strict}">
    <listOfCompartments><compartment id="c" constant="true"/></listOfCompartments>
    <listOfSpecies>
      <species id="A" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false" constant="false"/>
      <species id="B" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false" constant="false"/>
    </listOfSpecies>
    <listOfParameters>{parameters}</listOfParameters>
    <listOfReactions>
      <reaction id="R1" reversible="true" fast="false" {reaction_attrs}>
        <listOfReactants>
          <speciesReference species="A" stoichiometry="1" constant="true"/>
        </listOfReactants>
        <listOfProducts>
          <speciesReference species="B" stoichiometry="1" constant="true"/>
        </listOfProducts>
      </reaction>
    </listOfReactions>
    {objectives}
  </model>
</sbml>"#
    )
}

const BOUNDS: &str = r#"<parameter id="lb" value="-1000" constant="true"/>
    <parameter id="ub" value="1000" constant="true"/>"#;
const NAMES_BOTH: &str = r#"fbc:lowerFluxBound="lb" fbc:upperFluxBound="ub""#;
const OBJ: &str = r#"<fbc:listOfObjectives fbc:activeObjective="obj">
      <fbc:objective fbc:id="obj" fbc:type="maximize">
        <fbc:listOfFluxObjectives>
          <fbc:fluxObjective fbc:reaction="R1" fbc:coefficient="1"/>
        </fbc:listOfFluxObjectives>
      </fbc:objective>
    </fbc:listOfObjectives>"#;

fn ok_doc() -> String {
    doc(true, BOUNDS, NAMES_BOTH, OBJ)
}

#[test]
fn e_coli_core_resolves_its_bounds_from_parameters() {
    let m = ecoli();
    let i = m.reaction_index("R_ATPM").unwrap();
    assert_eq!((m.lower[i], m.upper[i]), (8.39, 1000.0));
    assert_eq!(m.reactions.len(), 95);
    assert_eq!(m.gene_products.len(), 137);
    assert!(m.strict);
}

#[test]
fn the_active_objective_is_the_one_the_model_names() {
    let m = ecoli();
    assert_eq!(m.objectives[m.active_objective].id, "obj");
    assert!(m.objectives[m.active_objective].maximize);
    let (r, c) = m.objectives[m.active_objective].terms[0];
    assert_eq!(
        (m.reactions[r].as_str(), c),
        ("R_BIOMASS_Ecoli_core_w_GAM", 1.0)
    );
}

#[test]
fn a_bound_naming_no_parameter_is_refused() {
    let text = doc(
        true,
        BOUNDS,
        r#"fbc:lowerFluxBound="nope" fbc:upperFluxBound="ub""#,
        OBJ,
    );
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::UnknownBoundParameter { parameter, .. } if parameter == "nope"
    ));
}

#[test]
fn a_bound_naming_a_non_constant_parameter_is_refused() {
    let params = r#"<parameter id="lb" value="-1000" constant="false"/>
    <parameter id="ub" value="1000" constant="true"/>"#;
    assert!(matches!(
        from_str(&doc(true, params, NAMES_BOTH, OBJ)).unwrap_err(),
        ModelError::NonConstantBoundParameter { parameter, .. } if parameter == "lb"
    ));
}

#[test]
fn a_reaction_without_both_bounds_under_strict_is_refused() {
    let text = doc(true, BOUNDS, r#"fbc:lowerFluxBound="lb""#, OBJ);
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::MissingBound { reaction } if reaction == "R1"
    ));
}

#[test]
fn a_reaction_without_bounds_is_unbounded_when_strict_is_false() {
    // the spec reads and reports `fbc:strict="false"` and still runs the analyses
    let m = from_str(&doc(false, BOUNDS, "", OBJ)).unwrap();
    assert!(!m.strict);
    assert_eq!((m.lower[0], m.upper[0]), (f64::NEG_INFINITY, f64::INFINITY));
}

#[test]
fn a_model_with_fbc_and_no_objective_is_refused() {
    let text = doc(true, BOUNDS, NAMES_BOTH, "");
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::NoObjective
    ));
}

#[test]
fn a_lower_bound_above_the_upper_bound_is_refused() {
    let params = r#"<parameter id="lb" value="10" constant="true"/>
    <parameter id="ub" value="5" constant="true"/>"#;
    assert!(matches!(
        from_str(&doc(true, params, NAMES_BOTH, OBJ)).unwrap_err(),
        ModelError::EmptyBoundRange { lower, upper, .. } if lower == 10.0 && upper == 5.0
    ));
}

#[test]
fn a_non_finite_bound_is_refused() {
    for value in ["NaN", "INF"] {
        let params = format!(
            r#"<parameter id="lb" value="{value}" constant="true"/>
    <parameter id="ub" value="1000" constant="true"/>"#
        );
        assert!(
            matches!(
                from_str(&doc(true, &params, NAMES_BOTH, OBJ)).unwrap_err(),
                ModelError::NonFiniteBound { parameter, .. } if parameter == "lb"
            ),
            "{value} was accepted"
        );
    }
}

#[test]
fn an_infinity_which_leaves_its_own_direction_unbounded_is_a_bound() {
    // The strict restrictions of fbc V2 name exactly two infinities as illegal: a
    // lowerFluxBound may not point to a parameter whose value is INF, and an upperFluxBound
    // may not point to one whose value is -INF. That leaves -INF a legal lower bound and INF
    // a legal upper one, which is also what an ABSENT bound already means here - so refusing
    // the explicit form gave one meaning two different answers, and refused models that real
    // tools write.
    let params = r#"<parameter id="lb" value="-INF" constant="true"/>
    <parameter id="ub" value="INF" constant="true"/>"#;
    let m = from_str(&doc(true, params, NAMES_BOTH, OBJ)).expect("the bounds are legal");
    assert_eq!((m.lower[0], m.upper[0]), (f64::NEG_INFINITY, f64::INFINITY));
}

#[test]
fn an_infinity_pointing_the_wrong_way_is_refused() {
    // the two the specification names, each tested in the direction it is illegal in
    for (params, bad) in [
        (
            r#"<parameter id="lb" value="INF" constant="true"/>
    <parameter id="ub" value="INF" constant="true"/>"#,
            "lb",
        ),
        (
            r#"<parameter id="lb" value="-INF" constant="true"/>
    <parameter id="ub" value="-INF" constant="true"/>"#,
            "ub",
        ),
    ] {
        assert!(
            matches!(
                from_str(&doc(true, params, NAMES_BOTH, OBJ)).unwrap_err(),
                ModelError::NonFiniteBound { ref parameter, .. } if parameter == bad
            ),
            "{bad} was accepted"
        );
    }
}

#[test]
fn a_quadratic_flux_objective_is_refused() {
    // the reader gives VariableType::Quadratic; the flux analyses are linear, so the model is
    // read and the analysis refused
    let text = ok_doc()
        .replace(
            "fbc/version2",
            "fbc/version3",
        )
        .replace(
            r#"<fbc:fluxObjective fbc:reaction="R1" fbc:coefficient="1"/>"#,
            r#"<fbc:fluxObjective fbc:reaction="R1" fbc:coefficient="1" fbc:variableType="quadratic"/>"#,
        );
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::QuadraticObjective { objective } if objective == "obj"
    ));
}

#[test]
fn a_model_with_user_defined_constraints_is_refused() {
    let text = ok_doc().replace("fbc/version2", "fbc/version3").replace(
        "</model>",
        r#"<fbc:listOfUserDefinedConstraints>
      <fbc:userDefinedConstraint fbc:id="u1" fbc:lowerBound="lb" fbc:upperBound="ub">
        <fbc:listOfUserDefinedConstraintComponents>
          <fbc:userDefinedConstraintComponent fbc:variable="R1" fbc:coefficient="1"
                                              fbc:variableType="linear"/>
        </fbc:listOfUserDefinedConstraintComponents>
      </fbc:userDefinedConstraint>
    </fbc:listOfUserDefinedConstraints>
  </model>"#,
    );
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::UserDefinedConstraints
    ));
}

#[test]
fn an_fbc_version_1_model_is_refused_with_an_error_naming_the_package() {
    // V1 carries listOfFluxBounds rather than bounds on the reaction; the reader reads them
    // since sbmlsim-sbml 0.87, and the model refuses them by name rather than solving a problem
    // without its bounds or failing on a bound it seems to lack
    let text = ok_doc()
        .replace("fbc/version2", "fbc/version1")
        .replace(NAMES_BOTH, "")
        .replace(
            "</listOfReactions>",
            r#"</listOfReactions>
    <fbc:listOfFluxBounds>
      <fbc:fluxBound fbc:reaction="R1" fbc:operation="greaterEqual" fbc:value="-1000"/>
    </fbc:listOfFluxBounds>"#,
        );
    let err = from_str(&text).unwrap_err();
    assert!(
        matches!(err, ModelError::FluxBoundsOfVersion1 { count: 1 }),
        "{err}"
    );
    assert!(err.to_string().contains("fbc version 1"), "{err}");
}
