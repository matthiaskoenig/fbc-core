//! The four FROG tables.

use fbc_core_algorithms::Status;
use fbc_core_frog::{FrogFvaSingle, FrogObjective, FrogTables, StatusCode, status_code, tables};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

#[test]
fn every_non_optimal_outcome_becomes_infeasible() {
    // FROG has exactly two statuses, so no third one is invented
    for s in [
        Status::Infeasible,
        Status::Unbounded,
        Status::Other("iteration limit".into()),
    ] {
        assert_eq!(status_code(&s), StatusCode::Infeasible);
    }
    assert_eq!(status_code(&Status::Optimal), StatusCode::Optimal);
}

#[test]
fn a_row_serialises_to_the_field_names_fbc_curation_reads() {
    let row = FrogFvaSingle {
        model: "e_coli_core".into(),
        objective: "obj".into(),
        reaction: "R_PGI".into(),
        flux: Some(4.86),
        status: StatusCode::Optimal,
        minimum: Some(0.0),
        maximum: Some(10.0),
        fraction_optimum: 1.0,
    };
    let json = serde_json::to_value(&row).unwrap();
    for key in [
        "model",
        "objective",
        "reaction",
        "flux",
        "status",
        "minimum",
        "maximum",
        "fraction_optimum",
    ] {
        assert!(json.get(key).is_some(), "missing {key}");
    }
    assert_eq!(json["status"], "optimal");
}

#[test]
fn a_missing_value_serialises_as_null_not_as_nan() {
    let row = FrogObjective {
        model: "m".into(),
        objective: "obj".into(),
        status: StatusCode::Infeasible,
        value: None,
    };
    let json = serde_json::to_string(&row).unwrap();
    assert!(json.contains(r#""value":null"#), "{json}");
    assert!(json.contains(r#""status":"infeasible""#), "{json}");
}

#[test]
fn the_tables_of_e_coli_core_have_a_row_per_objective_reaction_and_gene() {
    let m = ecoli();
    let t: FrogTables = tables(&m, "e_coli_core", 1.0);
    assert_eq!(t.objective.len(), 1);
    assert_eq!(t.fva.len(), 95);
    assert_eq!(t.reaction_deletion.len(), 95);
    assert_eq!(t.gene_deletion.len(), 137);
    assert!(t.objective.iter().all(|r| r.model == "e_coli_core"));
    assert!(
        t.fva
            .iter()
            .all(|r| r.objective == "obj" && r.fraction_optimum == 1.0)
    );
}

#[test]
fn the_objective_table_carries_the_growth_rate_cobrapy_reports() {
    let t = tables(&ecoli(), "e_coli_core", 1.0);
    assert_eq!(t.objective[0].status, StatusCode::Optimal);
    assert!((t.objective[0].value.unwrap() - 0.8739215069684303).abs() < 1e-9);
}

#[test]
fn the_gene_deletion_table_is_empty_when_a_model_has_no_gene_products() {
    // the header row of the file is Python's job; this crate produces rows, and there are none
    let text = std::fs::read_to_string("../model/tests/data/e_coli_core_no_genes.xml").unwrap();
    let m = FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap();
    let t = tables(&m, "e_coli_core_no_genes", 1.0);
    assert!(t.gene_deletion.is_empty());
    assert_eq!(t.objective.len(), 1);
    assert!(!t.reaction_deletion.is_empty());
}
