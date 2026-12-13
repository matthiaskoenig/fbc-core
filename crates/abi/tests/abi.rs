//! The JSON contract.

use fbc_core_abi::run_json;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli_text() -> String {
    std::fs::read_to_string(MODEL).unwrap()
}

fn json(model_text: &str, request: &str) -> serde_json::Value {
    serde_json::from_str(&run_json(model_text, request)).expect("the answer is always JSON")
}

fn message(v: &serde_json::Value) -> String {
    v["result"]["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("expected an error, got {v}"))
        .to_string()
}

#[test]
fn a_flux_balance_request_answers_with_the_growth_rate() {
    let v = json(&ecoli_text(), r#"{"algorithm":"fba"}"#);
    assert_eq!(v["abi_version"], 1);
    assert!(
        (v["result"]["ok"][0]["value"].as_f64().unwrap() - 0.8739215069684303).abs() < 1e-9,
        "{v}"
    );
}

#[test]
fn an_unknown_reaction_is_an_error_and_not_a_panic() {
    // Review Focus 1: a caller names reactions, never indices, so a bad name is a message
    let v = json(
        &ecoli_text(),
        r#"{"algorithm":"fva","fraction_of_optimum":1.0,"reactions":["R_nope"]}"#,
    );
    assert!(message(&v).contains("R_nope"), "{v}");
}

#[test]
fn an_unknown_gene_is_an_error_and_not_a_panic() {
    let v = json(
        &ecoli_text(),
        r#"{"algorithm":"gene_deletion","genes":["G_nope"]}"#,
    );
    assert!(message(&v).contains("G_nope"), "{v}");
}

#[test]
fn an_unknown_objective_is_an_error() {
    let v = json(
        &ecoli_text(),
        r#"{"algorithm":"fba","objective":"obj_nope"}"#,
    );
    assert!(message(&v).contains("obj_nope"), "{v}");
}

#[test]
fn an_fbc_version_1_document_is_an_error_with_its_message() {
    // Review Focus 4: an fbc V1 document, whose listOfFluxBounds the engine refuses by design
    let v1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core" level="3" version="1"
      xmlns:fbc="http://www.sbml.org/sbml/level3/version1/fbc/version1"
      fbc:required="false">
  <model id="v1">
    <listOfCompartments><compartment id="c" constant="true"/></listOfCompartments>
    <listOfSpecies><species id="S" compartment="c" hasOnlySubstanceUnits="true" boundaryCondition="false" constant="false"/></listOfSpecies>
    <listOfReactions><reaction id="R" reversible="false"/></listOfReactions>
    <fbc:listOfFluxBounds>
      <fbc:fluxBound fbc:reaction="R" fbc:operation="greaterEqual" fbc:value="0"/>
    </fbc:listOfFluxBounds>
  </model>
</sbml>"#;
    let v = json(v1, r#"{"algorithm":"fba"}"#);
    assert!(message(&v).contains("fbc version 1"), "{v}");
}

#[test]
fn a_request_that_is_not_json_is_an_error_and_not_a_panic() {
    let v = json(&ecoli_text(), "not json");
    assert!(!message(&v).is_empty(), "{v}");
}

#[test]
fn a_document_that_is_not_xml_is_an_error_and_not_a_panic() {
    let v = json("not xml", r#"{"algorithm":"fba"}"#);
    assert!(!message(&v).is_empty(), "{v}");
}

#[test]
fn every_algorithm_of_the_contract_answers() {
    for request in [
        r#"{"algorithm":"fba"}"#,
        r#"{"algorithm":"fva","fraction_of_optimum":1.0,"reactions":["R_PGI"]}"#,
        r#"{"algorithm":"reaction_deletion","reactions":["R_PGI"]}"#,
        r#"{"algorithm":"gene_deletion","genes":["G_b2276"]}"#,
        r#"{"algorithm":"frog","fraction_of_optimum":1.0}"#,
    ] {
        let v = json(&ecoli_text(), request);
        assert!(v["result"].get("ok").is_some(), "{request}: {v}");
    }
}

#[test]
fn a_request_may_ask_for_the_exact_mode_and_a_request_without_one_is_float() {
    let exact = json(&ecoli_text(), r#"{"algorithm":"fba","mode":"exact"}"#);
    assert!(
        exact["result"]["ok"][0]["exact_value"].as_str().is_some(),
        "{exact}"
    );
    let float = json(&ecoli_text(), r#"{"algorithm":"fba"}"#);
    assert!(float["result"]["ok"][0]["exact_value"].is_null(), "{float}");
}

#[test]
fn an_unknown_mode_is_an_error_and_not_a_silent_float_solve() {
    // a caller who misspells the mode must be told, not quietly given the default
    let v = json(&ecoli_text(), r#"{"algorithm":"fba","mode":"rational"}"#);
    let m = message(&v);
    assert!(m.contains("rational"), "{m}");
    assert!(m.contains("exact") && m.contains("float"), "{m}");
}

/// A model with no declared flux bounds, which a non-strict model may have: the engine reads an
/// absent bound as infinite, so the objective has no optimum. An explicitly infinite bound
/// PARAMETER is refused instead, which is a separate question about the reader.
const UNBOUNDED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core" level="3" version="1"
      xmlns:fbc="http://www.sbml.org/sbml/level3/version1/fbc/version2"
      fbc:required="false">
  <model id="unbounded" fbc:strict="false">
    <listOfCompartments>
      <compartment id="c" constant="true"/>
    </listOfCompartments>
    <listOfSpecies>
      <species id="S" compartment="c" hasOnlySubstanceUnits="true" boundaryCondition="true" constant="false"/>
    </listOfSpecies>
    <listOfReactions>
      <reaction id="R_out" reversible="false">
        <listOfReactants>
          <speciesReference species="S" stoichiometry="1" constant="true"/>
        </listOfReactants>
      </reaction>
    </listOfReactions>
    <fbc:listOfObjectives fbc:activeObjective="obj">
      <fbc:objective fbc:id="obj" fbc:type="maximize">
        <fbc:listOfFluxObjectives>
          <fbc:fluxObjective fbc:reaction="R_out" fbc:coefficient="1"/>
        </fbc:listOfFluxObjectives>
      </fbc:objective>
    </fbc:listOfObjectives>
  </model>
</sbml>"#;

#[test]
fn an_unbounded_direction_comes_back_as_null_with_a_status() {
    // Review Focus 2: a number JSON cannot hold must not take the answer down with it. An
    // unbounded objective has no value, and the contract says so with null and a status rather
    // than with a literal no JSON parser would accept
    let v = json(UNBOUNDED, r#"{"algorithm":"fba"}"#);
    assert_eq!(v["abi_version"], 1, "{v}");
    assert_eq!(v["result"]["ok"][0]["status"], "unbounded", "{v}");
    assert!(v["result"]["ok"][0]["value"].is_null(), "{v}");

    // and the text really is JSON: a non-finite literal would not survive the round trip
    let text = run_json(
        UNBOUNDED,
        r#"{"algorithm":"fva","fraction_of_optimum":1.0}"#,
    );
    let back: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    assert_eq!(back["abi_version"], 1);
}

#[test]
fn a_gene_is_named_by_its_id_or_its_label() {
    let by_id = json(
        &ecoli_text(),
        r#"{"algorithm":"gene_deletion","genes":["G_b2276"]}"#,
    );
    let by_label = json(
        &ecoli_text(),
        r#"{"algorithm":"gene_deletion","genes":["b2276"]}"#,
    );
    let one = |v: &serde_json::Value| v["result"]["ok"][0]["value"].as_f64().unwrap();
    assert!(
        (one(&by_id) - one(&by_label)).abs() < 1e-12,
        "{by_id} {by_label}"
    );
}

#[test]
fn a_subset_of_one_reaction_gives_one_row() {
    let v = json(
        &ecoli_text(),
        r#"{"algorithm":"reaction_deletion","reactions":["R_PGI"]}"#,
    );
    assert_eq!(v["result"]["ok"].as_array().unwrap().len(), 1, "{v}");
}

#[test]
fn two_runs_of_one_request_give_the_same_bytes() {
    let r = r#"{"algorithm":"frog","fraction_of_optimum":1.0}"#;
    assert_eq!(run_json(&ecoli_text(), r), run_json(&ecoli_text(), r));
}

#[test]
fn a_fraction_of_the_optimum_outside_zero_to_one_is_an_error() {
    // the contract is the one place every binding passes through, so the check belongs here
    // rather than in each of the three
    for bad in ["-0.5", "1.5", "2"] {
        let request = format!(r#"{{"algorithm":"fva","fraction_of_optimum":{bad}}}"#);
        let answer = run_json(&ecoli_text(), &request);
        let answer: String = answer.chars().take(200).collect();
        assert!(answer.contains("error"), "{bad} was accepted: {answer}");
        assert!(answer.contains("fraction_of_optimum"), "{bad}: {answer}");
    }
    for bad in ["-0.5", "1.5"] {
        let request = format!(r#"{{"algorithm":"frog","fraction_of_optimum":{bad}}}"#);
        assert!(
            run_json(&ecoli_text(), &request).contains("error"),
            "frog accepted {bad}"
        );
    }
}

#[test]
fn a_fraction_of_the_optimum_inside_zero_to_one_is_accepted() {
    for good in ["0", "0.5", "1", "1.0"] {
        let request = format!(r#"{{"algorithm":"fva","fraction_of_optimum":{good}}}"#);
        let answer: String = run_json(&ecoli_text(), &request)
            .chars()
            .take(200)
            .collect();
        assert!(!answer.contains("error"), "{good} was refused: {answer}");
    }
}

/// The names in one column of a table's rows, in the order the table gives them.
fn column(model_text: &str, request: &str, field: &str) -> Vec<String> {
    json(model_text, request)["result"]["ok"]
        .as_array()
        .unwrap_or_else(|| panic!("expected rows for {request}"))
        .iter()
        .map(|row| row[field].as_str().expect("a name").to_string())
        .collect()
}

#[test]
fn a_description_lists_every_row_each_table_will_have() {
    // The point of the call: a caller splitting a table across workers has to know which rows
    // the engine will report. These lists are checked against what the algorithms answer,
    // because a description that disagreed with them would build a report with a row missing,
    // and a FROG report missing a row is not a report.
    let text = ecoli_text();
    let described = json(&text, r#"{"algorithm":"describe"}"#)["result"]["ok"].clone();

    let listed = |key: &str| -> Vec<String> {
        described[key]
            .as_array()
            .unwrap_or_else(|| panic!("{key} is a list"))
            .iter()
            .map(|v| v.as_str().expect("a name").to_string())
            .collect()
    };

    assert_eq!(
        listed("reactions"),
        column(&text, r#"{"algorithm":"fva"}"#, "reaction"),
        "the variability rows"
    );
    assert_eq!(
        listed("reactions"),
        column(&text, r#"{"algorithm":"reaction_deletion"}"#, "id"),
        "the reaction deletion rows"
    );
    assert_eq!(
        listed("genes"),
        column(&text, r#"{"algorithm":"gene_deletion"}"#, "id"),
        "the gene deletion rows"
    );
    assert_eq!(
        listed("objectives"),
        column(&text, r#"{"algorithm":"fba"}"#, "objective_id"),
        "the objective rows"
    );

    assert_eq!(described["active_objective"], "obj");
    // The problem's own size, which is what makes one row of one model cost what it does.
    assert_eq!(described["species"], 72);
}

#[test]
fn a_description_solves_nothing() {
    // A caller asks what a run will cost before paying for any of it, so the answer carries no
    // solver outcome at all.
    let described = json(&ecoli_text(), r#"{"algorithm":"describe"}"#)["result"]["ok"].clone();
    assert!(
        described.get("status").is_none(),
        "no solver outcome: {described}"
    );
    assert!(
        described.get("value").is_none(),
        "no objective value: {described}"
    );
}

#[test]
fn a_description_of_a_model_with_no_genes_lists_none() {
    // The gene deletion table is empty for such a model, so the description has to say so
    // rather than leave a caller to find out by running it.
    let text = std::fs::read_to_string("../model/tests/data/e_coli_core_no_genes.xml").unwrap();
    let described = json(&text, r#"{"algorithm":"describe"}"#)["result"]["ok"].clone();
    assert_eq!(described["genes"].as_array().expect("a list").len(), 0);
    assert!(
        !described["reactions"]
            .as_array()
            .expect("a list")
            .is_empty()
    );
}

#[test]
fn about_needs_no_document_and_names_the_solver() {
    let v = json("", r#"{"algorithm":"about"}"#);
    let about = &v["result"]["ok"];
    assert_eq!(about["version"], fbc_core::VERSION, "{v}");
    assert_eq!(about["solver"], fbc_core::SOLVER);
    assert_eq!(about["solver_version"], fbc_core::SOLVER_VERSION);
    assert_eq!(about["abi_version"], 1);
    assert_eq!(about["software"]["frog"]["name"], "fbc-core");
    assert_eq!(
        about["software"]["solver"]["version"],
        fbc_core::SOLVER_VERSION
    );
}
