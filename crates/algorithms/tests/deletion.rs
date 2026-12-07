//! Single reaction and single gene deletion.

use fbc_core_algorithms::{Status, fba, gene_deletion, reaction_deletion};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";
const NO_GENES: &str = "../model/tests/data/e_coli_core_no_genes.xml";

fn from_str(text: &str) -> FbcModel {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text).unwrap().model).unwrap()
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string(MODEL).unwrap())
}

fn no_genes() -> FbcModel {
    from_str(&std::fs::read_to_string(NO_GENES).unwrap())
}

fn atpm_500() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap().replace(
        r#"<parameter id="R_ATPM_lower_bound" value="8.39""#,
        r#"<parameter id="R_ATPM_lower_bound" value="500""#,
    );
    from_str(&text)
}

/// The first ten reactions by sorted identifier: the subset of the benchmark.
fn reaction_subset(m: &FbcModel) -> Vec<usize> {
    let mut ids: Vec<&String> = m.reactions.iter().collect();
    ids.sort();
    ids.iter()
        .take(10)
        .map(|id| m.reaction_index(id).unwrap())
        .collect()
}

/// The first eight gene products by sorted identifier, plus `G_b2276` and `G_b0008`.
fn gene_subset(m: &FbcModel) -> Vec<usize> {
    let mut ids: Vec<&str> = m.gene_products.iter().map(|g| g.id.as_str()).collect();
    ids.sort();
    let mut chosen: Vec<&str> = ids.iter().take(8).copied().collect();
    for extra in ["G_b2276", "G_b0008"] {
        if ids.contains(&extra) && !chosen.contains(&extra) {
            chosen.push(extra);
        }
    }
    chosen.iter().map(|id| m.gene_index(id).unwrap()).collect()
}

/// The growth of one gene's deletion, for a test that reads as one call.
fn growth_without(m: &FbcModel, gene: &str) -> Option<f64> {
    gene_deletion(m, m.active_objective, &[m.gene_index(gene).unwrap()])[0].value
}

#[test]
fn knocking_out_an_essential_reaction_is_never_the_wild_type() {
    let m = ecoli();
    let i = m.reaction_index("R_ACONTa").unwrap();
    let rows = reaction_deletion(&m, m.active_objective, &[i]);
    assert_eq!(rows[0].id, "R_ACONTa");
    assert!(rows[0].value.unwrap().abs() < 1e-9, "{:?}", rows[0].value);
}

#[test]
fn the_regression_of_issue_108_cannot_recur() {
    // an `and` subunit must bite, an `or` isozyme must not
    let m = ecoli();
    let wild = fba(&m, m.active_objective).value.unwrap();
    assert!(growth_without(&m, "G_b2276").unwrap() < 0.5);
    assert!((growth_without(&m, "G_b0008").unwrap() - wild).abs() < 1e-9);
}

#[test]
fn the_nine_benchmark_genes_match_cobrapy() {
    // cobrapy 0.29.1 with GLPK, within the FROG tolerance of 1e-6
    const EXPECTED: [(&str, f64); 9] = [
        ("G_b0008", 0.8739215069684299),
        ("G_b0114", 0.7966959254309566),
        ("G_b0115", 0.7966959254309566),
        ("G_b0116", 0.782351052947739),
        ("G_b0118", 0.8739215069684314),
        ("G_b0351", 0.873921506968431),
        ("G_b0356", 0.8739215069684306),
        ("G_b0451", 0.8739215069684306),
        ("G_b2276", 0.21166294973531144),
    ];
    let m = ecoli();
    let rows = gene_deletion(&m, m.active_objective, &gene_subset(&m));
    assert_eq!(rows.len(), 9);
    let mut by_id: Vec<(&str, f64)> = rows
        .iter()
        .map(|r| (r.id.as_str(), r.value.unwrap()))
        .collect();
    by_id.sort_by(|a, b| a.0.cmp(b.0));
    for ((id, got), (want_id, want)) in by_id.iter().zip(EXPECTED) {
        assert_eq!(*id, want_id);
        assert!((got - want).abs() < 1e-6, "{id}: {got} against {want}");
    }
}

#[test]
fn the_ten_benchmark_reactions_match_cobrapy() {
    const EXPECTED: [(&str, f64); 10] = [
        ("R_ACALD", 0.8739215069684311),
        ("R_ACALDt", 0.873921506968431),
        ("R_ACKr", 0.873921506968431),
        ("R_ACONTa", -1.5830942166436959e-16),
        ("R_ACONTb", -5.152763445877522e-15),
        ("R_ACt2r", 0.873921506968431),
        ("R_ADK1", 0.8739215069684177),
        ("R_AKGDH", 0.8583074080226888),
        ("R_AKGt2r", 0.873921506968431),
        ("R_ALCD2x", 0.873921506968431),
    ];
    let m = ecoli();
    let rows = reaction_deletion(&m, m.active_objective, &reaction_subset(&m));
    assert_eq!(rows.len(), 10);
    for (row, (id, want)) in rows.iter().zip(EXPECTED) {
        assert_eq!(row.id, id);
        assert_eq!(row.status, Status::Optimal);
        assert!(
            (row.value.unwrap() - want).abs() < 1e-6,
            "{id}: {:?} against {want}",
            row.value
        );
    }
}

#[test]
fn a_gene_in_no_association_leaves_the_objective_at_the_wild_type() {
    let m = ecoli();
    let wild = fba(&m, m.active_objective).value.unwrap();
    let orphan = m
        .gene_products
        .iter()
        .find(|g| m.knockouts(&g.id).is_empty())
        .map(|g| g.id.clone());
    if let Some(g) = orphan {
        assert!((growth_without(&m, &g).unwrap() - wild).abs() < 1e-9);
    }
    // and a gene whose loss knocks out only reactions that carry no flux is the same case
    assert!((growth_without(&m, "G_b0451").unwrap() - wild).abs() < 1e-6);
}

#[test]
fn a_model_with_no_gene_products_has_an_empty_gene_deletion_table() {
    let m = no_genes();
    assert!(m.gene_products.is_empty());
    assert!(gene_deletion(&m, m.active_objective, &[]).is_empty());
}

#[test]
fn a_deletion_which_makes_the_model_infeasible_is_infeasible_not_zero() {
    // R_ATPM must carry at least 8.39, and nothing can make that ATP without glucose, so
    // deleting the supply leaves no feasible point at all. cobrapy reports exactly these two of
    // the 95 as infeasible. It is infeasible with no value, never a growth of zero
    let m = ecoli();
    for id in ["R_EX_glc__D_e", "R_GLCpts"] {
        let i = m.reaction_index(id).unwrap();
        let rows = reaction_deletion(&m, m.active_objective, &[i]);
        assert_eq!(rows[0].status, Status::Infeasible, "{id}");
        assert!(rows[0].value.is_none(), "{id}: {:?}", rows[0].value);
    }
}

#[test]
fn deleting_the_maintenance_requirement_frees_growth_rather_than_breaking_it() {
    // R_ATPM is a drain the model must satisfy; deleting it RELAXES the problem, so growth goes
    // UP to cobrapy's 0.916647463751049. Setting both of a reaction's bounds to zero removes
    // what it demands as well as what it supplies, which is easy to get backwards
    let m = ecoli();
    let i = m.reaction_index("R_ATPM").unwrap();
    let rows = reaction_deletion(&m, m.active_objective, &[i]);
    assert_eq!(rows[0].status, Status::Optimal);
    assert!(
        (rows[0].value.unwrap() - 0.916647463751049).abs() < 1e-6,
        "{:?}",
        rows[0].value
    );
}

#[test]
fn every_row_of_an_infeasible_model_is_infeasible() {
    let m = atpm_500();
    let rows = reaction_deletion(&m, m.active_objective, &[0, 1]);
    assert!(
        rows.iter()
            .all(|r| r.status == Status::Infeasible && r.value.is_none())
    );
}

#[test]
fn bounds_are_restored_after_every_deletion() {
    let m = ecoli();
    let wild = fba(&m, m.active_objective).value.unwrap();
    let rows = reaction_deletion(&m, m.active_objective, &reaction_subset(&m));
    assert_eq!(rows.len(), 10);
    // the wild type still solves to the same value, so no knockout leaked
    let again = reaction_deletion(&m, m.active_objective, &[]);
    assert!(again.is_empty());
    assert!((fba(&m, m.active_objective).value.unwrap() - wild).abs() < 1e-9);
}
