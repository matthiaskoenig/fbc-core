//! The report's files, against the ones `fbc_curation` writes.
//!
//! The fixture is a real report from `fbc_curation`'s own examples. A file written here has to
//! match it byte for byte: a FROG archive is read by other software, and a column order or a
//! number's spelling that differs is a report that silently says something else.

use fbc_core_frog::{FrogReport, files};

// Relative to the crate directory, which is where cargo runs a test from. The wasm32-wasip1
// runs go through wasmtime, whose sandbox maps `.` and `..` and nothing else: an absolute host
// path from CARGO_MANIFEST_DIR is unreachable there, and every fixture read would come back
// empty.
const DIR: &str = "tests/fixtures/cobrapy";

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{DIR}/{name}")).expect("the fixture file")
}

fn report() -> FrogReport {
    FrogReport::from_files(|name| std::fs::read_to_string(format!("{DIR}/{name}")).ok())
        .expect("the fixture report")
}

#[test]
fn the_objective_table_is_written_as_python_writes_it() {
    assert_eq!(report().objective_tsv(), fixture(files::OBJECTIVE));
}

#[test]
fn the_fva_table_is_written_as_python_writes_it() {
    assert_eq!(report().fva_tsv(), fixture(files::FVA));
}

#[test]
fn the_gene_deletion_table_is_written_as_python_writes_it() {
    assert_eq!(report().gene_deletion_tsv(), fixture(files::GENE_DELETION));
}

#[test]
fn the_reaction_deletion_table_is_written_as_python_writes_it() {
    assert_eq!(
        report().reaction_deletion_tsv(),
        fixture(files::REACTION_DELETION)
    );
}

#[test]
fn the_metadata_round_trips_through_its_own_json() {
    let written = report().metadata_json();
    let back: fbc_core_frog::FrogMetadata =
        serde_json::from_str(&written).expect("the metadata reads back");
    assert_eq!(back, report().metadata);
}

#[test]
fn the_metadata_keeps_every_field_python_wrote() {
    let original: serde_json::Value =
        serde_json::from_str(&fixture(files::METADATA)).expect("the fixture metadata");
    let written: serde_json::Value =
        serde_json::from_str(&report().metadata_json()).expect("the written metadata");
    assert_eq!(written, original);
}

#[test]
fn a_report_read_from_files_and_written_back_is_the_same_report() {
    let first = report();
    let files: std::collections::HashMap<String, String> = first
        .files()
        .into_iter()
        .map(|(n, t)| (n.to_string(), t))
        .collect();
    let second = FrogReport::from_files(|name| files.get(name).cloned()).expect("read back");
    assert_eq!(second.objective_tsv(), first.objective_tsv());
    assert_eq!(second.fva_tsv(), first.fva_tsv());
    assert_eq!(second.gene_deletion_tsv(), first.gene_deletion_tsv());
    assert_eq!(
        second.reaction_deletion_tsv(),
        first.reaction_deletion_tsv()
    );
}

#[test]
fn a_missing_file_is_named_rather_than_guessed_at() {
    let error = FrogReport::from_files(|name| {
        if name == files::FVA {
            None
        } else {
            std::fs::read_to_string(format!("{DIR}/{name}")).ok()
        }
    })
    .expect_err("a report with no fva table is not a report");
    assert!(error.to_string().contains(files::FVA), "{error}");
}
