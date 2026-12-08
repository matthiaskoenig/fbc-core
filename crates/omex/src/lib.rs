//! FROG reports in a COMBINE archive: one route for Rust, Python and the browser.
//!
//! A FROG archive's layout is a set of decisions - where the model goes, which entry is the
//! master, what a report's directory is called, what happens to a report already under the
//! same key. A decision made once per host is a decision that drifts, which is what happened
//! when the report model existed in both Python and Rust. Those decisions live here, and the
//! command line, the Python binding and a page all reach them through this crate.
//!
//! The container is [`pymetadata_core`], which is already the archive implementation for
//! Python and for the browser. This crate adds no zip and no manifest code of its own: what
//! it adds is where a FROG report sits inside one and how it is found again.
//!
//! Nothing here touches a filesystem. Archives go in and come out as bytes, so the command
//! line writes them to a file and a page offers them as a download, through the same calls.

use std::collections::BTreeMap;

use fbc_core_frog::{FrogReport, files};
use md5::Digest as _;
use pymetadata_core::{Archive, Entry, OmexError};

/// The COMBINE format URI of each kind of file a FROG archive carries.
pub mod formats {
    /// The prefix every COMBINE format URI shares.
    pub const PREFIX: &str = "http://identifiers.org/combine.specifications/";

    /// The archive itself.
    pub const OMEX: &str = "http://identifiers.org/combine.specifications/omex";
    /// The manifest.
    pub const MANIFEST: &str = "http://identifiers.org/combine.specifications/omex-manifest";
    /// An SBML document.
    pub const SBML: &str = "http://identifiers.org/combine.specifications/sbml";
    /// A whole report as one JSON document.
    pub const FROG_JSON: &str = "http://identifiers.org/combine.specifications/frog-json-version-1";
    /// What produced a report.
    pub const FROG_METADATA: &str =
        "http://identifiers.org/combine.specifications/frog-metadata-version-1";
    /// The objective table.
    pub const FROG_OBJECTIVE: &str =
        "http://identifiers.org/combine.specifications/frog-objective-version-1";
    /// The flux variability table.
    pub const FROG_FVA: &str = "http://identifiers.org/combine.specifications/frog-fva-version-1";
    /// The gene deletion table.
    pub const FROG_GENE_DELETION: &str =
        "http://identifiers.org/combine.specifications/frog-genedeletion-version-1";
    /// The reaction deletion table.
    pub const FROG_REACTION_DELETION: &str =
        "http://identifiers.org/combine.specifications/frog-reactiondeletion-version-1";
}

/// Where every FROG report lives inside an archive.
pub const FROG_PREFIX: &str = "./FROG";

/// The format URI of each file of a report held as TSV.
fn format_of(file: &str) -> &'static str {
    match file {
        files::METADATA => formats::FROG_METADATA,
        files::OBJECTIVE => formats::FROG_OBJECTIVE,
        files::FVA => formats::FROG_FVA,
        files::GENE_DELETION => formats::FROG_GENE_DELETION,
        files::REACTION_DELETION => formats::FROG_REACTION_DELETION,
        _ => formats::FROG_JSON,
    }
}

/// Why an archive could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    /// The container refused it.
    #[error("{0}")]
    Omex(#[from] OmexError),
    /// The archive declares no SBML model.
    #[error(
        "the archive declares no SBML model in its manifest, and the model is what a FROG \
         report is about"
    )]
    NoModel,
    /// A report inside the archive could not be read.
    #[error("the report in {directory} could not be read: {reason}")]
    Report {
        /// Which directory it was in.
        directory: String,
        /// What was wrong with it.
        reason: String,
    },
}

/// A report to put in an archive, and what to call its directory.
pub struct ReportEntry {
    /// The directory under `./FROG`, which is normally the curator's name.
    pub key: String,
    /// The report.
    pub report: FrogReport,
}

/// The model an archive is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// The name the archive gives it.
    pub filename: String,
    /// The document.
    pub text: String,
}

/// A report found inside an archive, with where it was found.
pub struct FoundReport {
    /// The directory it was in, under `./FROG`.
    pub key: String,
    /// Its location in the archive, which is what the manifest declared.
    pub location: String,
    /// The report.
    pub report: FrogReport,
}

/// The md5 of some bytes, as a FROG report records it.
pub fn md5_of(bytes: &[u8]) -> String {
    let mut hasher = md5::Md5::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// The sha256 of some bytes, as a FROG report records it.
pub fn sha256_of(bytes: &[u8]) -> String {
    let mut hasher = sha2::Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// A new archive holding a model and a set of reports.
///
/// The model sits at the root under its own name and is the master entry, which is what tells
/// a reader which document the archive is about. Each report gets its own directory under
/// `./FROG`, and every file in it is declared in the manifest with the format URI that says
/// what it is: a reader finds a FROG report by those URIs and never by the path, so a file
/// left undeclared is a file no reader sees.
pub fn write(model: &Model, reports: &[ReportEntry]) -> Result<Vec<u8>, ArchiveError> {
    let mut archive = Archive::new();
    add_model(&mut archive, model)?;
    for entry in reports {
        add_report(&mut archive, entry, model)?;
    }
    Ok(archive.to_bytes()?)
}

/// The same reports added to an archive that already exists.
///
/// Everything already in the archive is kept, a report from an earlier run included, unless it
/// sits under the same key: a key names one report, and writing a second one there replaces
/// it rather than leaving two reports a reader cannot tell apart. A model already declared is
/// left as it is.
pub fn add_to(bytes: &[u8], reports: &[ReportEntry]) -> Result<Vec<u8>, ArchiveError> {
    // The model the archive already carries, which is what the added reports are about.
    let model = model_in(bytes)?;
    let mut archive = Archive::from_bytes(bytes)?;
    for entry in reports {
        add_report(&mut archive, entry, &model)?;
    }
    Ok(archive.to_bytes()?)
}

/// A bare SBML document wrapped in an archive of its own, with itself as the master entry.
pub fn wrap(model: &Model) -> Result<Vec<u8>, ArchiveError> {
    write(model, &[])
}

fn add_model(archive: &mut Archive, model: &Model) -> Result<(), ArchiveError> {
    let entry = Entry::new(&format!("./{}", model.filename), formats::SBML, true)?;
    archive.set_entry(entry, model.text.as_bytes().to_vec())?;
    Ok(())
}

fn add_report(
    archive: &mut Archive,
    entry: &ReportEntry,
    model: &Model,
) -> Result<(), ArchiveError> {
    // The model column and the metadata's model_filename have to agree with the name the
    // archive actually gives the document, or a comparison refuses the report.
    let mut report = entry.report.named(&model.filename);
    // And the digests have to be of the document the archive is carrying. The archive holds
    // those bytes, so it takes them rather than trusting a caller to have hashed the same
    // file: a report whose digest names another document is a report about another document.
    let bytes = model.text.as_bytes();
    report.metadata.model_md5 = md5_of(bytes);
    report.metadata.model_sha256 = Some(sha256_of(bytes));
    for (file, text) in report.files() {
        let location = format!("{FROG_PREFIX}/{}/{file}", entry.key);
        let declared = Entry::new(&location, format_of(file), false)?;
        archive.set_entry(declared, text.into_bytes())?;
    }
    Ok(())
}

/// The model an archive declares.
pub fn model_in(bytes: &[u8]) -> Result<Model, ArchiveError> {
    let mut archive = Archive::from_bytes(bytes)?;
    let location = archive
        .declared_entries()
        .iter()
        .find(|entry| entry.format == formats::SBML)
        .map(|entry| entry.location.clone())
        .ok_or(ArchiveError::NoModel)?;
    let text = String::from_utf8_lossy(archive.entry_bytes(&location)?).into_owned();
    let filename = location.rsplit('/').next().unwrap_or(&location).to_string();
    Ok(Model { filename, text })
}

/// Every FROG report an archive holds.
///
/// Found through the manifest's metadata entries, because that is how the format says a report
/// is found: the four tables are read from the directory that metadata sits in, by the
/// filenames the format fixes. A directory of correct tables with no manifest entry is not a
/// report, here or in `fbc_curation`.
///
/// Deciding what counts as a report is this crate's job rather than a caller's: a page that
/// matched a filename or read a manifest itself would have learned the format.
pub fn read(bytes: &[u8]) -> Result<Vec<FoundReport>, ArchiveError> {
    let mut archive = Archive::from_bytes(bytes)?;
    let directories: Vec<(String, String)> = archive
        .declared_entries()
        .iter()
        .filter(|entry| entry.format == formats::FROG_METADATA)
        .map(|entry| {
            let location = entry.location.clone();
            let directory = location
                .rsplit_once('/')
                .map(|(head, _)| head.to_string())
                .unwrap_or_default();
            (directory, location)
        })
        .collect();

    let mut found = Vec::new();
    for (directory, location) in directories {
        let mut texts: BTreeMap<String, String> = BTreeMap::new();
        for file in [
            files::METADATA,
            files::OBJECTIVE,
            files::FVA,
            files::GENE_DELETION,
            files::REACTION_DELETION,
        ] {
            let at = format!("{directory}/{file}");
            if let Ok(bytes) = archive.entry_bytes(&at) {
                texts.insert(
                    file.to_string(),
                    String::from_utf8_lossy(bytes).into_owned(),
                );
            }
        }
        let report = FrogReport::from_files(|name| texts.get(name).cloned()).map_err(|e| {
            ArchiveError::Report {
                directory: directory.clone(),
                reason: e.to_string(),
            }
        })?;
        found.push(FoundReport {
            key: key_of(&directory),
            location,
            report,
        });
    }
    Ok(found)
}

/// The directory a report sits in, without the `./FROG/` in front of it.
fn key_of(directory: &str) -> String {
    directory
        .strip_prefix(&format!("{FROG_PREFIX}/"))
        .unwrap_or(directory)
        .to_string()
}
