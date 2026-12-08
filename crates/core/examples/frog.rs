//! A FROG analysis of an SBML model, from Rust: the four tables, and the whole report as a
//! COMBINE archive.
//!
//! ```bash
//! cargo run --release -p fbc-core --example frog -- e_coli_core.xml e_coli_core.omex
//! ```

use fbc_core::ReportOptions;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(output)) = (args.next(), args.next()) else {
        return Err("usage: frog <model.xml> <report.omex>".into());
    };
    let text = std::fs::read_to_string(&model)?;

    // the four tables of a FROG report
    let tables = fbc_core::frog(&text)?;
    for row in &tables.objective {
        match row.value {
            Some(value) => println!("objective {}: optimal, {value}", row.objective),
            None => println!("objective {}: infeasible", row.objective),
        }
    }
    println!("{} flux variability rows", tables.fva.len());
    println!("{} reaction deletions", tables.reaction_deletion.len());
    println!("{} gene deletions", tables.gene_deletion.len());

    // the whole report: the tables, and the record of what produced them, beside the model
    let filename = Path::new(&model).file_name().and_then(|n| n.to_str());
    let options = ReportOptions::default();
    let archive = fbc_core::archive(filename.unwrap_or("model.xml"), &text, &tables, &options)?;
    std::fs::write(&output, archive)?;
    println!(
        "{output}: fbc-core {}, {} {}",
        fbc_core::VERSION,
        fbc_core::SOLVER,
        fbc_core::SOLVER_VERSION
    );
    Ok(())
}
