//! The archive half of the contract: FROG reports into and out of a COMBINE archive.
//!
//! The algorithms answer in JSON, because their answers are numbers. An archive is a zip, so
//! these calls take and give bytes. What crosses in JSON is only the description of what to
//! build, which keeps every decision about the format - where a file goes, what declares it,
//! what a report's directory is called - inside [`fbc_core_omex`] rather than in a caller.
//!
//! A caller that has just computed the four tables hands them over with the record of what
//! produced them, and gets archive bytes. A caller holding an archive hands the bytes over and
//! gets the model and the reports inside it. Neither reads a manifest or matches a filename.

use fbc_core_frog::{FrogMetadata, FrogReport, FrogTables};
use fbc_core_omex::{ArchiveError, Model, ReportEntry};
use serde::{Deserialize, Serialize};

/// One report to put in an archive.
#[derive(Debug, Deserialize)]
pub struct ReportSpec {
    /// The directory it goes in, under `./FROG`. Normally the curator's name.
    pub key: String,
    /// What produced it. Left out, the report is this engine's own, and the record is the
    /// one [`fbc_core::metadata`] writes from `key`, `date` and `environment`: a caller which
    /// ran the engine never has to know what a report says about the software behind it.
    #[serde(default)]
    pub metadata: Option<FrogMetadata>,
    /// The day the report is dated, as `YYYY-MM-DD`, when `metadata` is left out. A caller
    /// in a page passes it, because the module has no clock.
    #[serde(default)]
    pub date: Option<String>,
    /// Where it ran, when `metadata` is left out.
    #[serde(default)]
    pub environment: Option<String>,
    /// The numbers.
    #[serde(flatten)]
    pub tables: FrogTables,
}

/// What to build an archive from.
#[derive(Debug, Deserialize)]
pub struct ArchiveSpec {
    /// The name the model gets inside the archive.
    pub filename: String,
    /// The document.
    pub model: String,
    /// The reports to put beside it.
    pub reports: Vec<ReportSpec>,
    /// Archive bytes to add the reports to, rather than starting a new archive.
    ///
    /// Everything already in that archive is kept. Left out, a new archive is written with the
    /// model as its master entry.
    #[serde(default)]
    pub into: Option<Vec<u8>>,
}

/// A report an archive held.
#[derive(Debug, Serialize)]
pub struct FoundSpec {
    /// The directory it was in, under `./FROG`.
    pub key: String,
    /// Where the manifest declared it.
    pub location: String,
    /// The report.
    pub report: FrogReport,
}

/// What an archive held.
#[derive(Debug, Serialize)]
pub struct ArchiveContents {
    /// The name the archive gives the model.
    pub filename: String,
    /// The document.
    pub model: String,
    /// Every FROG report in it.
    pub reports: Vec<FoundSpec>,
}

/// Archive bytes built from the description, or why they could not be.
///
/// Every failure is a message rather than a panic, because this is reached across a foreign
/// function boundary where a panic kills the module.
pub fn write(spec_json: &str) -> Result<Vec<u8>, String> {
    let spec: ArchiveSpec = serde_json::from_str(spec_json)
        .map_err(|e| format!("the archive description could not be read: {e}"))?;

    let model = Model {
        filename: spec.filename,
        text: spec.model,
    };
    let reports: Vec<ReportEntry> = spec
        .reports
        .into_iter()
        .map(|r| {
            let metadata = r.metadata.unwrap_or_else(|| {
                fbc_core::metadata(&fbc_core::ReportOptions {
                    key: r.key.clone(),
                    date: r.date,
                    environment: r.environment,
                })
            });
            ReportEntry {
                key: r.key,
                report: FrogReport {
                    metadata,
                    tables: r.tables,
                },
            }
        })
        .collect();

    let result = match spec.into {
        Some(bytes) => fbc_core_omex::add_to(&bytes, &reports),
        None => fbc_core_omex::write(&model, &reports),
    };
    result.map_err(describe)
}

/// What an archive holds, as JSON, or why it could not be read.
pub fn read(bytes: &[u8]) -> Result<String, String> {
    let model = fbc_core_omex::model_in(bytes).map_err(describe)?;
    let found = fbc_core_omex::read(bytes).map_err(describe)?;
    let contents = ArchiveContents {
        filename: model.filename,
        model: model.text,
        reports: found
            .into_iter()
            .map(|r| FoundSpec {
                key: r.key,
                location: r.location,
                report: r.report,
            })
            .collect(),
    };
    serde_json::to_string(&contents).map_err(|e| format!("the contents could not be written: {e}"))
}

fn describe(error: ArchiveError) -> String {
    error.to_string()
}
