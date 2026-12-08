//! FROG curation of SBML `fbc` models: one dependency, and the two calls most callers need.
//!
//! ```no_run
//! let text = std::fs::read_to_string("e_coli_core.xml")?;
//!
//! // the four tables of a FROG report
//! let tables = fbc_core::frog(&text)?;
//!
//! // the whole report, the tables and the record of what produced them, as a COMBINE archive
//! let options = fbc_core::ReportOptions::default();
//! let archive = fbc_core::archive("e_coli_core.xml", &text, &tables, &options)?;
//! std::fs::write("e_coli_core.omex", archive)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Everything else is here too, under the crate it comes from: [`algorithms`] for one analysis
//! at a time, [`model`] for the model itself, [`omex`] for reading an archive back. A caller
//! never needs to depend on those crates or on the SBML reader directly.

use std::collections::BTreeMap;

pub use fbc_core_algorithms as algorithms;
pub use fbc_core_frog::report::FROG_VERSION;
pub use fbc_core_frog::{
    FrogFvaSingle, FrogGeneDeletion, FrogMetadata, FrogObjective, FrogReactionDeletion, FrogReport,
    FrogTables, ReportError, StatusCode, Tool, files,
};
pub use fbc_core_lp::{SOLVER, SOLVER_VERSION};
pub use fbc_core_model as model;
pub use fbc_core_omex as omex;

pub use fbc_core_algorithms::Mode;
pub use fbc_core_model::FbcModel;

/// The version of the engine, which a FROG report names as the software that produced it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where the engine lives, which a FROG report records beside its name.
pub const URL: &str = "https://github.com/matthiaskoenig/fbc-core";

/// Why a model could not be analysed, or a report could not be written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The document is not SBML the reader accepts.
    #[error("the document could not be read: {0}")]
    Read(#[from] sbmlsim_sbml::ReadError),
    /// The document is SBML, but not a model the engine can analyse.
    #[error("the model could not be built: {0}")]
    Model(#[from] fbc_core_model::ModelError),
    /// A setting no analysis can be run with.
    #[error("{0}")]
    Setting(String),
    /// The archive could not be written.
    #[error("the archive could not be written: {0}")]
    Archive(#[from] fbc_core_omex::ArchiveError),
}

/// Reads an SBML document into the model every algorithm works on.
pub fn read(sbml: &str) -> Result<FbcModel, Error> {
    Ok(read_with_id(sbml)?.1)
}

/// The model's identifier, which the tables carry in their `model` column, and the model.
fn read_with_id(sbml: &str) -> Result<(String, FbcModel), Error> {
    let document = sbmlsim_sbml::read(sbml)?;
    let model = FbcModel::from_sbml(&document.model)?;
    Ok((document.model.id.clone().unwrap_or_default(), model))
}

/// The four tables of a FROG report of an SBML document.
///
/// Every objective, with the variability table at 100 % of the optimum, in floating point:
/// what a FROG report asks for. [`frog_with`] takes the fraction and the arithmetic.
pub fn frog(sbml: &str) -> Result<FrogTables, Error> {
    frog_with(sbml, 1.0, Mode::Float)
}

/// The four tables, with the variability table at `fraction_of_optimum` of the optimum and in
/// the arithmetic `mode` names.
pub fn frog_with(sbml: &str, fraction_of_optimum: f64, mode: Mode) -> Result<FrogTables, Error> {
    let fraction =
        fbc_core_algorithms::fraction_of_optimum(fraction_of_optimum).map_err(Error::Setting)?;
    let (id, model) = read_with_id(sbml)?;
    Ok(fbc_core_frog::tables_with(&model, &id, fraction, mode))
}

/// The software a report of this engine names: the engine itself, and the solver in it.
pub fn software() -> BTreeMap<String, Tool> {
    BTreeMap::from([
        ("frog".to_string(), Tool::with_url("fbc-core", VERSION, URL)),
        ("solver".to_string(), Tool::new(SOLVER, SOLVER_VERSION)),
    ])
}

/// What a report records about itself, beyond what the engine knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportOptions {
    /// The directory the report goes in, under `./FROG`, which is also its `frog_id`. Normally
    /// the curator's name; `fbc-core` by default.
    pub key: String,
    /// The day the report is dated, as `YYYY-MM-DD`. Left out, today where the target has a
    /// clock, and undated where it has none (`wasm32-unknown-unknown`).
    pub date: Option<String>,
    /// Where it ran. Left out, the operating system.
    pub environment: Option<String>,
}

impl Default for ReportOptions {
    fn default() -> Self {
        ReportOptions {
            key: "fbc-core".to_string(),
            date: None,
            environment: None,
        }
    }
}

/// The record of what produced a report: this engine and its solver, the date and the place.
///
/// The model's name and digests are left empty, because the archive takes them from the
/// document it actually carries.
pub fn metadata(options: &ReportOptions) -> FrogMetadata {
    let os = std::env::consts::OS;
    FrogMetadata {
        frog_version: FROG_VERSION.to_string(),
        model_filename: String::new(),
        model_md5: String::new(),
        model_sha256: None,
        frog_id: Some(options.key.clone()),
        frog_date: options.date.clone().or_else(today),
        software: software(),
        environment: options
            .environment
            .clone()
            .or_else(|| (!os.is_empty()).then(|| os.to_string())),
    }
}

/// A FROG report of the document, as the bytes of a COMBINE archive.
///
/// `filename` is what the archive calls the model, and what the report is about. The tables
/// are the ones [`frog`] gave for this same document; the record of what produced them is
/// [`metadata`]. The archive is laid out by [`omex`], the same way the command line, Python and
/// a page lay it out.
pub fn archive(
    filename: &str,
    sbml: &str,
    tables: &FrogTables,
    options: &ReportOptions,
) -> Result<Vec<u8>, Error> {
    let model = fbc_core_omex::Model {
        filename: filename.to_string(),
        text: sbml.to_string(),
    };
    let entry = fbc_core_omex::ReportEntry {
        key: options.key.clone(),
        report: FrogReport {
            metadata: metadata(options),
            tables: tables.clone(),
        },
    };
    Ok(fbc_core_omex::write(&model, &[entry])?)
}

/// Today, as `YYYY-MM-DD` in UTC, where the target has a clock to ask.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn today() -> Option<String> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some(civil(seconds / 86_400))
}

/// Today, where the target has a clock to ask: `wasm32-unknown-unknown` has none.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub fn today() -> Option<String> {
    None
}

/// Days since 1970-01-01 as a civil date, by Howard Hinnant's algorithm.
#[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), allow(dead_code))]
fn civil(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::civil;

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), "1970-01-01");
        assert_eq!(civil(11_016), "2000-02-29");
        assert_eq!(civil(20_795), "2026-12-08");
    }
}
