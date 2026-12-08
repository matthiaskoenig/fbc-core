//! A FROG analysis of an SBML model, from Rust: the four tables of a FROG report.
//!
//! ```bash
//! cargo run --release -p fbc-core-frog --example frog -- crates/model/tests/data/e_coli_core.xml > e_coli_core.frog.json
//! ```
//!
//! The tables go to standard output as JSON, and a summary of them to standard error.

use fbc_core_frog::tables;
use fbc_core_model::FbcModel;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: frog <model.xml>")?;

    // sbmlsim-sbml reads the document, and fbc-core-model takes the fbc package out of it
    let text = std::fs::read_to_string(&path)?;
    let document = sbmlsim_sbml::read(&text)?;
    let model = FbcModel::from_sbml(&document.model)?;

    // every objective, at 100 % of the optimum in the flux variability table
    let model_id = document.model.id.clone().unwrap_or_default();
    let frog = tables(&model, &model_id, 1.0);

    for row in &frog.objective {
        match row.value {
            Some(value) => eprintln!("objective {}: optimal, {value}", row.objective),
            None => eprintln!("objective {}: infeasible", row.objective),
        }
    }
    eprintln!("{} flux variability rows", frog.fva.len());
    eprintln!("{} reaction deletions", frog.reaction_deletion.len());
    eprintln!("{} gene deletions", frog.gene_deletion.len());

    println!("{}", serde_json::to_string_pretty(&frog)?);
    Ok(())
}
