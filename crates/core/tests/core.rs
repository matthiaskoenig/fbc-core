//! The two calls most callers need, as a caller makes them.

use fbc_core::{Error, Mode, ReportOptions, SOLVER, SOLVER_VERSION, StatusCode, VERSION};

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn model_text() -> String {
    std::fs::read_to_string(MODEL).expect("the e_coli_core fixture")
}

#[test]
fn frog_gives_the_four_tables() {
    let tables = fbc_core::frog(&model_text()).unwrap();
    assert_eq!(tables.objective.len(), 1);
    assert_eq!(tables.objective[0].status, StatusCode::Optimal);
    // the growth rate cobrapy gives for e_coli_core
    let value = tables.objective[0].value.unwrap();
    assert!((value - 0.8739215069684303).abs() < 1e-9, "{value}");
    assert_eq!(tables.fva.len(), 95);
    assert_eq!(tables.reaction_deletion.len(), 95);
    assert_eq!(tables.gene_deletion.len(), 137);
    assert!(
        tables
            .objective
            .iter()
            .all(|row| row.model == "e_coli_core")
    );
}

#[test]
fn the_archive_reads_back_as_the_report_written() {
    let text = model_text();
    let tables = fbc_core::frog(&text).unwrap();
    let options = ReportOptions {
        key: "curator".to_string(),
        date: Some("2026-12-08".to_string()),
        environment: Some("a test".to_string()),
    };
    let bytes = fbc_core::archive("e_coli_core.xml", &text, &tables, &options).unwrap();

    let found = fbc_core::omex::read(&bytes).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].key, "curator");
    let report = &found[0].report;
    let metadata = &report.metadata;
    assert_eq!(metadata.model_filename, "e_coli_core.xml");
    assert_eq!(metadata.model_md5, fbc_core::omex::md5_of(text.as_bytes()));
    // a report held as TSV files carries its id with `_tsv`, as the format asks
    assert_eq!(metadata.frog_id.as_deref(), Some("curator_tsv"));
    assert_eq!(metadata.frog_date.as_deref(), Some("2026-12-08"));
    assert_eq!(metadata.environment.as_deref(), Some("a test"));
    assert_eq!(metadata.software["frog"].name, "fbc-core");
    assert_eq!(metadata.software["frog"].version.as_deref(), Some(VERSION));
    assert_eq!(metadata.software["solver"].name, SOLVER);
    assert_eq!(
        metadata.software["solver"].version.as_deref(),
        Some(SOLVER_VERSION)
    );
    assert_eq!(report.tables.fva.len(), tables.fva.len());
    assert_eq!(report.tables.objective[0].value, tables.objective[0].value);

    let model = fbc_core::omex::model_in(&bytes).unwrap();
    assert_eq!(model.filename, "e_coli_core.xml");
    assert_eq!(model.text, text);
}

#[test]
fn a_report_is_dated_and_placed_by_default() {
    let metadata = fbc_core::metadata(&ReportOptions::default());
    assert_eq!(metadata.frog_id.as_deref(), Some("fbc-core"));
    let date = metadata
        .frog_date
        .expect("a date, where the target has a clock");
    assert_eq!(date.len(), 10, "{date}");
    // the operating system, where the target has one to name
    let os = std::env::consts::OS;
    assert_eq!(
        metadata.environment.as_deref(),
        (!os.is_empty()).then_some(os)
    );
}

#[test]
fn what_is_not_a_model_is_refused_in_words() {
    match fbc_core::frog("<not a model/>") {
        Err(error @ Error::Read(_)) => {
            assert!(
                error
                    .to_string()
                    .starts_with("the document could not be read")
            )
        }
        other => panic!("expected a refusal to read, got {other:?}"),
    }
}

#[test]
fn a_fraction_outside_zero_to_one_is_refused() {
    match fbc_core::frog_with(&model_text(), 1.5, Mode::Float) {
        Err(Error::Setting(message)) => assert!(message.contains("from 0 to 1"), "{message}"),
        other => panic!("expected a refused setting, got {other:?}"),
    }
}
