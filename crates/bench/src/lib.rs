//! The subsets of the light benchmark, shared by the benchmark and anything that checks it.
//!
//! They are fixed and deterministic so that two runs and two machines compare. The two named
//! gene products are not decoration: `G_b2276` is one subunit of the NADH dehydrogenase complex
//! joined by `and`, so its loss must knock out `R_NADH16`, and `G_b0008` has the isozyme `talA`
//! joined by `or`, so its loss must change nothing. Those are the two cases cameo got silently
//! wrong for years, and a benchmark without them would have been green throughout.

use fbc_core_model::FbcModel;

/// The model of the benchmark.
pub const MODEL: &str = "../model/tests/data/e_coli_core.xml";

/// Reads the benchmark model.
pub fn model() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).expect("the benchmark model is readable");
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).expect("it reads").model).expect("it builds")
}

/// The first ten reactions by sorted identifier.
pub fn reactions(m: &FbcModel) -> Vec<usize> {
    let mut ids: Vec<&String> = m.reactions.iter().collect();
    ids.sort();
    ids.iter()
        .take(10)
        .map(|id| m.reaction_index(id).expect("it is a reaction"))
        .collect()
}

/// The first eight gene products by sorted identifier, plus `G_b2276` and `G_b0008`.
pub fn genes(m: &FbcModel) -> Vec<usize> {
    let mut ids: Vec<&str> = m.gene_products.iter().map(|g| g.id.as_str()).collect();
    ids.sort();
    let mut chosen: Vec<&str> = ids.iter().take(8).copied().collect();
    for extra in ["G_b2276", "G_b0008"] {
        if ids.contains(&extra) && !chosen.contains(&extra) {
            chosen.push(extra);
        }
    }
    chosen
        .iter()
        .map(|id| m.gene_index(id).expect("it is a gene product"))
        .collect()
}
