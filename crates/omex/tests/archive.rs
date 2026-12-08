//! Every FROG archive of `fbc_curation`'s examples reads here and writes back the same.
//!
//! These are real archives, written by the Python package. Reading one and writing it again
//! has to give the same entry locations, the same formats and the same file contents: a FROG
//! archive is read by other software, and an archive that merely resembles the original is one
//! that quietly says something else.

use fbc_core_omex::{FROG_PREFIX, Model, ReportEntry, formats};

// Relative to the crate directory, as the rest of the workspace's tests do it: wasmtime runs
// the wasm32-wasip1 tests with only `.` and `..` mapped, so an absolute host path would not be
// readable there.
const FIXTURES: &str = "tests/fixtures";

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/{name}")).expect("the fixture archive")
}

const EXAMPLES: [&str; 2] = ["e_coli_core_FROG.omex", "e_coli_core_no_genes_FROG.omex"];

#[test]
fn every_example_archive_declares_a_model() {
    for name in EXAMPLES {
        let model = fbc_core_omex::model_in(&fixture(name)).expect(name);
        assert!(
            model.filename.ends_with(".xml"),
            "{name}: {}",
            model.filename
        );
        assert!(model.text.contains("<sbml"), "{name}");
    }
}

#[test]
fn every_example_archive_holds_the_reports_python_put_in_it() {
    for name in EXAMPLES {
        let found = fbc_core_omex::read(&fixture(name)).expect(name);
        // Each archive carries one report per curator, as TSV files. frog.json is the same
        // report in another spelling and is not read as a second one.
        let mut keys: Vec<&str> = found.iter().map(|r| r.key.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["cobrapy", "fbc-core"], "{name}");
    }
}

#[test]
fn a_report_read_from_an_archive_and_written_back_is_the_same_bytes() {
    for name in EXAMPLES {
        let bytes = fixture(name);
        let model = fbc_core_omex::model_in(&bytes).expect(name);
        let found = fbc_core_omex::read(&bytes).expect(name);

        let reports: Vec<ReportEntry> = found
            .iter()
            .map(|r| ReportEntry {
                key: r.key.clone(),
                report: r.report.clone(),
            })
            .collect();
        let written = fbc_core_omex::write(&model, &reports).expect(name);

        // The same reports come back out, file for file.
        let again = fbc_core_omex::read(&written).expect(name);
        assert_eq!(again.len(), found.len(), "{name}");
        for (a, b) in found.iter().zip(again.iter()) {
            assert_eq!(a.key, b.key, "{name}");
            assert_eq!(a.report.objective_tsv(), b.report.objective_tsv(), "{name}");
            assert_eq!(a.report.fva_tsv(), b.report.fva_tsv(), "{name}");
            assert_eq!(
                a.report.gene_deletion_tsv(),
                b.report.gene_deletion_tsv(),
                "{name}"
            );
            assert_eq!(
                a.report.reaction_deletion_tsv(),
                b.report.reaction_deletion_tsv(),
                "{name}"
            );
            assert_eq!(a.report.metadata_json(), b.report.metadata_json(), "{name}");
        }
        assert_eq!(
            fbc_core_omex::model_in(&written).expect(name),
            model,
            "{name}"
        );
    }
}

#[test]
fn a_written_archive_puts_every_file_where_python_puts_it() {
    let bytes = fixture(EXAMPLES[0]);
    let model = fbc_core_omex::model_in(&bytes).expect("the model");
    let found = fbc_core_omex::read(&bytes).expect("the reports");
    let reports: Vec<ReportEntry> = found
        .into_iter()
        .map(|r| ReportEntry {
            key: r.key,
            report: r.report,
        })
        .collect();
    let written = fbc_core_omex::write(&model, &reports).expect("written");

    let archive = pymetadata_core::Archive::from_bytes(&written).expect("a readable archive");
    let locations: Vec<&str> = archive.locations().collect();
    for expected in [
        "./e_coli_core.xml",
        "./FROG/cobrapy/metadata.json",
        "./FROG/cobrapy/01_objective.tsv",
        "./FROG/cobrapy/02_fva.tsv",
        "./FROG/cobrapy/03_gene_deletion.tsv",
        "./FROG/cobrapy/04_reaction_deletion.tsv",
        "./FROG/fbc-core/01_objective.tsv",
    ] {
        assert!(
            locations.contains(&expected),
            "{expected} missing: {locations:?}"
        );
    }
}

#[test]
fn a_written_archive_declares_each_file_with_the_format_that_identifies_it() {
    let bytes = fixture(EXAMPLES[0]);
    let model = fbc_core_omex::model_in(&bytes).expect("the model");
    let found = fbc_core_omex::read(&bytes).expect("the reports");
    let reports: Vec<ReportEntry> = found
        .into_iter()
        .map(|r| ReportEntry {
            key: r.key,
            report: r.report,
        })
        .collect();
    let written = fbc_core_omex::write(&model, &reports).expect("written");

    let archive = pymetadata_core::Archive::from_bytes(&written).expect("a readable archive");
    let format_at = |location: &str| {
        archive
            .declared_entries()
            .iter()
            .find(|e| e.location == location)
            .map(|e| e.format.clone())
            .unwrap_or_else(|| panic!("{location} is not declared"))
    };

    assert_eq!(format_at("./e_coli_core.xml"), formats::SBML);
    assert_eq!(
        format_at("./FROG/cobrapy/metadata.json"),
        formats::FROG_METADATA
    );
    assert_eq!(
        format_at("./FROG/cobrapy/01_objective.tsv"),
        formats::FROG_OBJECTIVE
    );
    assert_eq!(format_at("./FROG/cobrapy/02_fva.tsv"), formats::FROG_FVA);
    assert_eq!(
        format_at("./FROG/cobrapy/03_gene_deletion.tsv"),
        formats::FROG_GENE_DELETION
    );
    assert_eq!(
        format_at("./FROG/cobrapy/04_reaction_deletion.tsv"),
        formats::FROG_REACTION_DELETION
    );

    // The model is the entry a reader opens first.
    let master = archive
        .declared_entries()
        .iter()
        .find(|e| e.master)
        .expect("an archive names the document it is about");
    assert_eq!(master.location, "./e_coli_core.xml");
}

#[test]
fn adding_a_report_keeps_everything_already_in_the_archive() {
    let bytes = fixture(EXAMPLES[0]);
    let before = fbc_core_omex::read(&bytes).expect("the reports");
    let mut report = before[0].report.clone();
    report.metadata.frog_id = Some("another".to_string());

    let after_bytes = fbc_core_omex::add_to(
        &bytes,
        &[ReportEntry {
            key: "another".to_string(),
            report,
        }],
    )
    .expect("added");

    let after = fbc_core_omex::read(&after_bytes).expect("the reports again");
    let mut keys: Vec<&str> = after.iter().map(|r| r.key.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["another", "cobrapy", "fbc-core"]);

    // And the model that was in it is still in it.
    assert_eq!(
        fbc_core_omex::model_in(&after_bytes)
            .expect("the model")
            .filename,
        "e_coli_core.xml"
    );
}

#[test]
fn a_report_written_under_a_key_that_is_taken_replaces_it_rather_than_doubling_it() {
    let bytes = fixture(EXAMPLES[0]);
    let before = fbc_core_omex::read(&bytes).expect("the reports");
    let report = before[0].report.clone();
    let after_bytes = fbc_core_omex::add_to(
        &bytes,
        &[ReportEntry {
            key: "cobrapy".to_string(),
            report,
        }],
    )
    .expect("added");
    let after = fbc_core_omex::read(&after_bytes).expect("the reports again");
    assert_eq!(after.len(), before.len());
}

#[test]
fn a_bare_model_gets_an_archive_of_its_own_with_itself_as_the_master() {
    let model = Model {
        filename: "m.xml".to_string(),
        text: "<?xml version=\"1.0\"?><sbml level=\"3\" version=\"1\"/>".to_string(),
    };
    let bytes = fbc_core_omex::wrap(&model).expect("wrapped");
    assert_eq!(fbc_core_omex::model_in(&bytes).expect("the model"), model);
    assert!(fbc_core_omex::read(&bytes).expect("no reports").is_empty());
}

#[test]
fn an_archive_with_no_model_is_refused_in_words_rather_than_guessed_at() {
    let mut archive = pymetadata_core::Archive::new();
    archive
        .set_entry(
            pymetadata_core::Entry::new("./notes.txt", "text/plain", false).expect("an entry"),
            b"nothing here".to_vec(),
        )
        .expect("set");
    let bytes = archive.to_bytes().expect("bytes");
    let error = fbc_core_omex::model_in(&bytes).expect_err("there is no model");
    assert!(error.to_string().contains("no SBML model"), "{error}");
}

#[test]
fn the_digests_are_the_ones_the_report_records() {
    // The values the Python package recorded for this exact document.
    let bytes = fixture(EXAMPLES[0]);
    let model = fbc_core_omex::model_in(&bytes).expect("the model");
    let found = fbc_core_omex::read(&bytes).expect("the reports");
    let recorded = &found[0].report.metadata;
    assert_eq!(
        fbc_core_omex::md5_of(model.text.as_bytes()),
        recorded.model_md5
    );
    if let Some(sha) = &recorded.model_sha256 {
        assert_eq!(&fbc_core_omex::sha256_of(model.text.as_bytes()), sha);
    }
}

#[test]
fn the_frog_directory_is_where_the_format_puts_it() {
    assert_eq!(FROG_PREFIX, "./FROG");
}

#[test]
fn an_archive_names_the_model_the_same_way_in_the_tables_and_in_the_metadata() {
    // The FROG comparison refuses a report whose `model` column and `model_filename` disagree.
    // The engine's tables carry whatever identifier the caller gave them, so the archive is
    // what makes the two agree rather than the caller remembering to.
    let bytes = fixture(EXAMPLES[0]);
    let found = fbc_core_omex::read(&bytes).expect("the reports");
    let mut report = found[0].report.clone();
    for row in &mut report.tables.objective {
        row.model = "something-else".to_string();
    }
    report.metadata.model_filename = "also-wrong.xml".to_string();

    let model = Model {
        filename: "e_coli_core.xml".to_string(),
        text: fbc_core_omex::model_in(&bytes).expect("the model").text,
    };
    let written = fbc_core_omex::write(
        &model,
        &[ReportEntry {
            key: "fbc-core".to_string(),
            report,
        }],
    )
    .expect("written");

    let back = fbc_core_omex::read(&written).expect("read back");
    let report = &back[0].report;
    assert_eq!(report.metadata.model_filename, "e_coli_core.xml");
    for row in &report.tables.objective {
        assert_eq!(row.model, "e_coli_core.xml");
    }
    for row in &report.tables.fva {
        assert_eq!(row.model, "e_coli_core.xml");
    }
    for row in &report.tables.gene_deletion {
        assert_eq!(row.model, "e_coli_core.xml");
    }
    for row in &report.tables.reaction_deletion {
        assert_eq!(row.model, "e_coli_core.xml");
    }
}

#[test]
fn an_archive_digests_the_document_it_is_actually_carrying() {
    // A caller that hashed a different file, or did not hash at all, would otherwise produce a
    // report whose digest names another document. The archive has the bytes; it takes them.
    let bytes = fixture(EXAMPLES[0]);
    let model = fbc_core_omex::model_in(&bytes).expect("the model");
    let found = fbc_core_omex::read(&bytes).expect("the reports");
    let mut report = found[0].report.clone();
    report.metadata.model_md5 = "not a digest".to_string();
    report.metadata.model_sha256 = None;

    let written = fbc_core_omex::write(
        &model,
        &[ReportEntry {
            key: "fbc-core".to_string(),
            report,
        }],
    )
    .expect("written");

    let back = &fbc_core_omex::read(&written).expect("read back")[0]
        .report
        .metadata;
    assert_eq!(back.model_md5, fbc_core_omex::md5_of(model.text.as_bytes()));
    assert_eq!(
        back.model_sha256.as_deref(),
        Some(fbc_core_omex::sha256_of(model.text.as_bytes()).as_str())
    );
}

#[test]
fn a_report_may_arrive_without_the_fields_the_archive_decides() {
    // The archive names the document it is carrying and digests its bytes, so a caller
    // building a report to put in one has nothing useful to say about either. Requiring the
    // fields anyway made a caller invent values it knew would be thrown away.
    let bytes = fixture(EXAMPLES[0]);
    let model = fbc_core_omex::model_in(&bytes).expect("the model");
    let tables = fbc_core_omex::read(&bytes).expect("the reports")[0]
        .report
        .tables
        .clone();

    let described = serde_json::json!({
        "frog_version": "0.0.2",
        "frog_id": "fbc-core",
        "frog_date": "2026-12-08",
        "software": { "frog": { "name": "fbc-core", "version": "0.1.5" } },
        "environment": "a test",
    });
    let metadata: fbc_core_frog::FrogMetadata =
        serde_json::from_value(described).expect("metadata with no model named");
    assert_eq!(metadata.model_filename, "");
    assert_eq!(metadata.model_md5, "");

    let written = fbc_core_omex::write(
        &model,
        &[ReportEntry {
            key: "fbc-core".to_string(),
            report: fbc_core_frog::FrogReport { metadata, tables },
        }],
    )
    .expect("written");

    // What the archive put there instead.
    let back = &fbc_core_omex::read(&written).expect("read back")[0]
        .report
        .metadata;
    assert_eq!(back.model_filename, model.filename);
    assert_eq!(back.model_md5, fbc_core_omex::md5_of(model.text.as_bytes()));
    assert_eq!(
        back.model_sha256.as_deref(),
        Some(fbc_core_omex::sha256_of(model.text.as_bytes()).as_str())
    );
}
