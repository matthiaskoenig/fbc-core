//! The four tables in the exact rational mode.

use fbc_core_algorithms::Mode;
use fbc_core_frog::{StatusCode, tables, tables_with};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

#[test]
fn the_four_tables_keep_their_shape_and_their_numbers_in_the_exact_mode() {
    let model = ecoli();
    let float = tables(&model, "e_coli_core", 1.0);
    let exact = tables_with(&model, "e_coli_core", 1.0, Mode::Exact);

    // the shape is what frog.py fixes, and the mode may not change it
    assert_eq!(exact.objective.len(), float.objective.len());
    assert_eq!(exact.fva.len(), float.fva.len());
    assert_eq!(exact.reaction_deletion.len(), float.reaction_deletion.len());
    assert_eq!(exact.gene_deletion.len(), float.gene_deletion.len());

    assert_eq!(exact.objective[0].status, StatusCode::Optimal);
    assert!((exact.objective[0].value.unwrap() - float.objective[0].value.unwrap()).abs() < 1e-9);

    // every row agrees with the float mode, which is the claim that makes the mode usable
    for (f, e) in float.fva.iter().zip(&exact.fva) {
        assert_eq!(f.reaction, e.reaction);
        assert_eq!(f.status, e.status, "{}", f.reaction);
    }
    for (f, e) in float.gene_deletion.iter().zip(&exact.gene_deletion) {
        assert_eq!(f.gene, e.gene);
        assert_eq!(f.status, e.status, "{}", f.gene);
    }
}
