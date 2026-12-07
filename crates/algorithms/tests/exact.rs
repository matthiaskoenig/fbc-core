//! Every algorithm in the exact rational mode.

use fbc_core_algorithms::{
    Mode, Status, fba, fba_with, fva, fva_with, gene_deletion, gene_deletion_with,
    reaction_deletion, reaction_deletion_with,
};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

/// The first ten reactions by name, as the benchmark uses.
fn reactions(model: &FbcModel) -> Vec<usize> {
    let mut names: Vec<&String> = model.reactions.iter().collect();
    names.sort();
    names
        .into_iter()
        .take(10)
        .map(|n| model.reaction_index(n).unwrap())
        .collect()
}

fn genes(model: &FbcModel) -> Vec<usize> {
    let mut names: Vec<String> = model.gene_products.iter().map(|g| g.id.clone()).collect();
    names.sort();
    names
        .into_iter()
        .take(8)
        .map(|n| model.gene_index(&n).unwrap())
        .collect()
}

#[test]
fn flux_balance_agrees_between_the_modes_and_reports_a_fraction() {
    let model = ecoli();
    let float = fba(&model, 0);
    let exact = fba_with(&model, 0, Mode::Exact);
    assert_eq!(exact.status, Status::Optimal);
    assert!((exact.value.unwrap() - float.value.unwrap()).abs() < 1e-9);
    assert!(exact.exact_value.is_some());
    assert!(float.exact_value.is_none());
}

#[test]
fn flux_variability_agrees_between_the_modes() {
    let model = ecoli();
    let subset = reactions(&model);
    let float = fva(&model, 0, 1.0, &subset);
    let exact = fva_with(&model, 0, 1.0, &subset, Mode::Exact);
    assert_eq!(float.len(), exact.len());
    for (f, e) in float.iter().zip(&exact) {
        assert_eq!(f.reaction, e.reaction);
        assert_eq!(f.status, e.status, "{}", f.reaction);
        for (a, b) in [(f.minimum, e.minimum), (f.maximum, e.maximum)] {
            match (a, b) {
                (Some(a), Some(b)) => {
                    assert!((a - b).abs() < 1e-9, "{}: {a} against {b}", f.reaction)
                }
                (None, None) => {}
                _ => panic!("{}: {a:?} against {b:?}", f.reaction),
            }
        }
    }
}

#[test]
fn reaction_deletion_agrees_between_the_modes() {
    let model = ecoli();
    let subset = reactions(&model);
    let float = reaction_deletion(&model, 0, &subset);
    let exact = reaction_deletion_with(&model, 0, &subset, Mode::Exact);
    for (f, e) in float.iter().zip(&exact) {
        assert_eq!(f.id, e.id);
        assert_eq!(f.status, e.status, "{}", f.id);
        match (f.value, e.value) {
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-9, "{}: {a} against {b}", f.id),
            (None, None) => {}
            _ => panic!("{}: {:?} against {:?}", f.id, f.value, e.value),
        }
    }
}

#[test]
fn gene_deletion_agrees_between_the_modes() {
    let model = ecoli();
    let subset = genes(&model);
    let float = gene_deletion(&model, 0, &subset);
    let exact = gene_deletion_with(&model, 0, &subset, Mode::Exact);
    for (f, e) in float.iter().zip(&exact) {
        assert_eq!(f.id, e.id);
        assert_eq!(f.status, e.status, "{}", f.id);
        match (f.value, e.value) {
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-9, "{}: {a} against {b}", f.id),
            (None, None) => {}
            _ => panic!("{}: {:?} against {:?}", f.id, f.value, e.value),
        }
    }
}

#[test]
fn the_exact_mode_reaches_the_regression_of_issue_108() {
    // the one case the engine exists to get right, in the alternative mode too
    let model = ecoli();
    let wild = fba_with(&model, 0, Mode::Exact).value.unwrap();
    let complex = model.gene_index("G_b2276").unwrap();
    let isozyme = model.gene_index("G_b0008").unwrap();
    let rows = gene_deletion_with(&model, 0, &[complex, isozyme], Mode::Exact);
    assert!(rows[0].value.unwrap() < 0.5, "{:?}", rows[0]);
    assert!(
        (rows[1].value.unwrap() - wild).abs() < 1e-9,
        "{:?}",
        rows[1]
    );
}

#[test]
fn ten_exact_runs_of_every_algorithm_are_bit_identical() {
    let model = ecoli();
    let subset = reactions(&model);
    let gs = genes(&model);
    let bits = |v: Option<f64>| v.map(f64::to_bits);
    for _ in 0..10 {
        assert_eq!(
            bits(fba_with(&model, 0, Mode::Exact).value),
            bits(fba_with(&model, 0, Mode::Exact).value)
        );
        let a = fva_with(&model, 0, 1.0, &subset, Mode::Exact);
        let b = fva_with(&model, 0, 1.0, &subset, Mode::Exact);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(bits(x.minimum), bits(y.minimum));
            assert_eq!(bits(x.maximum), bits(y.maximum));
        }
        let c = gene_deletion_with(&model, 0, &gs, Mode::Exact);
        let d = gene_deletion_with(&model, 0, &gs, Mode::Exact);
        for (x, y) in c.iter().zip(&d) {
            assert_eq!(bits(x.value), bits(y.value));
        }
    }
}
