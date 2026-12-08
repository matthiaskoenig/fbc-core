//! Single reaction and single gene deletion.

use fbc_core_algorithms::{Status, fba, gene_deletion, reaction_deletion};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";
const NO_GENES: &str = "../model/tests/data/e_coli_core_no_genes.xml";
const IJR904: &str = "../model/tests/data/iJR904.xml";

fn from_str(text: &str) -> FbcModel {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text).unwrap().model).unwrap()
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string(MODEL).unwrap())
}

fn ijr904() -> FbcModel {
    from_str(&std::fs::read_to_string(IJR904).unwrap())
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
fn a_gene_whose_knockouts_carry_no_flux_leaves_the_objective_at_the_wild_type() {
    // every one of e_coli_core's 137 gene products appears in some association, so the
    // genuinely associationless case is pinned at the model layer instead
    // (a_gene_product_in_no_association_knocks_out_nothing of crates/model). What this covers
    // is the neighbouring case: a gene whose loss does disable reactions, none of which the
    // optimum needs
    let m = ecoli();
    let wild = fba(&m, m.active_objective).value.unwrap();
    // the gene has to disable something, or the test is the associationless case under another
    // name; searching for one rather than naming one keeps it honest if the model changes
    let gene = m
        .gene_products
        .iter()
        .map(|g| g.id.clone())
        .find(|id| {
            !m.knockouts(id).is_empty()
                && (growth_without(&m, id).unwrap_or(0.0) - wild).abs() < 1e-6
        })
        .expect("e_coli_core has a gene that disables reactions the optimum does not need");
    assert!(!m.knockouts(&gene).is_empty());
    assert!((growth_without(&m, &gene).unwrap() - wild).abs() < 1e-6);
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
fn bounds_are_restored_between_the_entries_of_one_batch() {
    // a later entry of a batch must see the model as it was, not as the entries before it left
    // it. Deleting an essential reaction first and a harmless one second gives the harmless
    // one's own value only if the first was restored; without the restore the second row would
    // carry both knockouts and come back at zero
    let m = ecoli();
    let essential = m.reaction_index("R_ACONTa").unwrap();
    let harmless = m.reaction_index("R_ACALD").unwrap();
    let alone = reaction_deletion(&m, m.active_objective, &[harmless]);
    let after = reaction_deletion(&m, m.active_objective, &[essential, harmless]);
    assert_eq!(after.len(), 2);
    assert!(
        after[0].value.unwrap().abs() < 1e-9,
        "the first is essential"
    );
    assert!(
        (after[1].value.unwrap() - alone[0].value.unwrap()).abs() < 1e-9,
        "the second saw the first one's knockout: {:?} against {:?}",
        after[1].value,
        alone[0].value
    );
}

#[test]
fn ten_runs_of_every_algorithm_give_bit_identical_output() {
    // the spec asks for ten runs of the light subset, not of one call of one algorithm, and
    // flux variability is where #110 found a solver non-deterministic in the first place
    let m = ecoli();
    let o = m.active_objective;
    let rs = reaction_subset(&m);
    let gs = gene_subset(&m);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..10 {
        seen.insert(format!(
            "{:?}{:?}{:?}{:?}",
            fba(&m, o).fluxes,
            fbc_core_algorithms::fva(&m, o, 1.0, &rs)
                .iter()
                .map(|r| (r.minimum, r.maximum, r.flux))
                .collect::<Vec<_>>(),
            reaction_deletion(&m, o, &rs)
                .iter()
                .map(|r| r.value)
                .collect::<Vec<_>>(),
            gene_deletion(&m, o, &gs)
                .iter()
                .map(|r| r.value)
                .collect::<Vec<_>>(),
        ));
    }
    assert_eq!(seen.len(), 1, "the light subset is not reproducible");
}

/// The reactions whose deletion a solve given the wild type's basis cannot do.
///
/// Each of these seven ends in `no acceptable pivot in the dual simplex` when the solve starts
/// from that basis, and in zero growth when it starts from the logical one. HiGHS 1.16.1, through
/// cobrapy, reports zero growth for all seven, which is what they are: deleting a reaction that
/// biomass needs leaves a model that still satisfies its maintenance demand and grows by nothing.
const LETHAL_IN_IJR904: [&str; 7] = [
    "R_DHPPDA2",
    "R_GTPCII2",
    "R_PMDPHT",
    "R_PNTK",
    "R_RBFK",
    "R_RBFSa",
    "R_RBFSb",
];

/// The gene products of iJR904 whose deletion the same solve cannot do.
const LETHAL_GENES_IN_IJR904: [&str; 4] = ["G_b0415", "G_b1277", "G_b1662", "G_b3974"];

#[test]
fn a_lethal_reaction_deletion_is_zero_growth_and_not_infeasible() {
    // a deletion that leaves no feasible point is a different claim from one that leaves no
    // growth, and the specification asks for the difference, so a solve that cannot be done is
    // not allowed to stand as the first of them
    let m = ijr904();
    let picked: Vec<usize> = LETHAL_IN_IJR904
        .iter()
        .map(|id| m.reactions.iter().position(|r| r == id).expect(id))
        .collect();
    let rows = reaction_deletion(&m, m.active_objective, &picked);
    assert_eq!(rows.len(), LETHAL_IN_IJR904.len());
    for row in &rows {
        assert_eq!(
            row.status,
            Status::Optimal,
            "{} is {:?}",
            row.id,
            row.status
        );
        let value = row.value.expect("a value");
        assert!(value.abs() < 1e-6, "{} grew by {value}", row.id);
    }
}

#[test]
fn a_lethal_gene_deletion_is_zero_growth_and_not_infeasible() {
    let m = ijr904();
    let picked: Vec<usize> = LETHAL_GENES_IN_IJR904
        .iter()
        .map(|id| m.gene_products.iter().position(|g| g.id == *id).expect(id))
        .collect();
    let rows = gene_deletion(&m, m.active_objective, &picked);
    assert_eq!(rows.len(), LETHAL_GENES_IN_IJR904.len());
    for row in &rows {
        assert_eq!(
            row.status,
            Status::Optimal,
            "{} is {:?}",
            row.id,
            row.status
        );
        let value = row.value.expect("a value");
        assert!(value.abs() < 1e-6, "{} grew by {value}", row.id);
    }
}
