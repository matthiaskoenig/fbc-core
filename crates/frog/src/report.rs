//! The FROG report: its metadata, the files it consists of, and reading them back.
//!
//! The four tables of [`crate::FrogTables`] are the numbers. A report is those numbers plus
//! the record of what produced them, written as the files the FROG specification fixes:
//! `metadata.json`, `frog.json` and four TSV files. Every filename, every column name and
//! every number's spelling is decided here and nowhere else, so that the command line, the
//! Python binding and a browser all write the same report.
//!
//! Nothing here reaches a clock, a filesystem or a network. The date and the model's
//! filename are parameters, because the wasm module has neither; files come out as text and
//! go back in as text.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{FrogFvaSingle, FrogGeneDeletion, FrogObjective, FrogReactionDeletion, FrogTables};

/// The version of the FROG format these files are written in.
pub const FROG_VERSION: &str = "0.0.2";

/// The name of each file of a report.
pub mod files {
    /// The report as one JSON document.
    pub const FROG_JSON: &str = "frog.json";
    /// What produced the report.
    pub const METADATA: &str = "metadata.json";
    /// One row per objective.
    pub const OBJECTIVE: &str = "01_objective.tsv";
    /// One row per reaction, per objective.
    pub const FVA: &str = "02_fva.tsv";
    /// One row per gene product, per objective.
    pub const GENE_DELETION: &str = "03_gene_deletion.tsv";
    /// One row per reaction, per objective.
    pub const REACTION_DELETION: &str = "04_reaction_deletion.tsv";
}

/// A piece of software that had a hand in the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tool {
    /// What it is called.
    pub name: String,
    /// Which version of it ran. The key is always present; the value may be absent.
    pub version: Option<String>,
    /// Where to find it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl Tool {
    /// A tool with a version and no url.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Tool {
            name: name.into(),
            version: Some(version.into()),
            url: None,
        }
    }

    /// A tool with a version and a url.
    pub fn with_url(
        name: impl Into<String>,
        version: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        Tool {
            name: name.into(),
            version: Some(version.into()),
            url: Some(url.into()),
        }
    }
}

/// What produced a report, written as `metadata.json`.
///
/// Optional properties are left out of the JSON rather than written as null, which is what
/// the FROG metadata schema asks for. `software.solver.version` is not optional in practice:
/// a report without it does not survive a write and a read back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrogMetadata {
    /// The version of the format.
    #[serde(default = "default_frog_version")]
    pub frog_version: String,
    /// The file the report is about, as the archive names it.
    ///
    /// Absent when a report is being built to go into an archive: the archive names the
    /// document it is actually carrying, which is what stops a report describing a different
    /// file than the one beside it. A report read back always carries it.
    #[serde(default)]
    pub model_filename: String,
    /// The md5 of that file's bytes.
    ///
    /// Absent for the same reason as [`Self::model_filename`]: the archive takes the digest
    /// from the bytes it is carrying rather than from what a caller claims about them.
    #[serde(default)]
    pub model_md5: String,
    /// The sha256 of that file's bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_sha256: Option<String>,
    /// What tells this report apart from another of the same model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frog_id: Option<String>,
    /// The day it was made, as `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frog_date: Option<String>,
    /// Every piece of software that had a hand in it, by role.
    pub software: BTreeMap<String, Tool>,
    /// Where it ran.
    pub environment: Option<String>,
}

fn default_frog_version() -> String {
    FROG_VERSION.to_string()
}

impl FrogMetadata {
    /// The id a report held as TSV files carries.
    ///
    /// The format appends `_tsv`, so that the same report written as JSON and as tables does
    /// not collide under one id when both are in an archive.
    pub fn tsv_id(&self) -> Option<String> {
        self.frog_id.as_ref().map(|id| {
            if id.ends_with("_tsv") {
                id.clone()
            } else {
                format!("{id}_tsv")
            }
        })
    }
}

/// A whole FROG report: what produced it, and the four tables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogReport {
    /// What produced it.
    pub metadata: FrogMetadata,
    /// The numbers.
    #[serde(flatten)]
    pub tables: FrogTables,
}

/// Why a report could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    /// A file the report needs is not there.
    Missing(String),
    /// A file is there but could not be read.
    Malformed {
        /// Which file.
        file: String,
        /// What was wrong with it.
        reason: String,
    },
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReportError::Missing(file) => write!(f, "the report has no {file}"),
            ReportError::Malformed { file, reason } => {
                write!(f, "{file} could not be read: {reason}")
            }
        }
    }
}

impl std::error::Error for ReportError {}

/// A number as a FROG TSV spells it.
///
/// A value the solver did not give is an empty field: the FROG specification says so under
/// "Numeric and special values in TSV files", and a zero would be an answer that was never
/// computed.
///
/// Everything else is spelled exactly as Python's `repr` spells it, because that is what
/// wrote every published FROG archive and what a reader comparing two reports as text will
/// have on the other side. The shortest text that reads back as the same double, in fixed
/// notation while the decimal point sits within the range `repr` keeps it in, and in
/// exponential notation outside it - where Rust's own `{}` would keep writing zeroes.
pub fn number(value: Option<f64>) -> String {
    let v = match value {
        None => return String::new(),
        Some(v) if v.is_nan() => return String::new(),
        Some(v) => v,
    };
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    python_repr(v)
}

/// A float as Python's `repr` writes it.
fn python_repr(v: f64) -> String {
    if v == 0.0 {
        // Both zeroes keep their sign, as repr does.
        return if v.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }

    // Rust's `{:e}` is the shortest round-trip form, which is the same set of digits repr
    // picks; what differs is only where the decimal point is written.
    let scientific = format!("{v:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("Rust writes an exponent in `{:e}`");
    let exponent: i32 = exponent.parse().expect("Rust writes a whole exponent");

    // repr keeps fixed notation while the decimal point stays inside this range, and goes
    // exponential outside it: 1e15 is written out in full, 1e16 is not; 1e-4 is written out
    // in full, 1e-5 is not.
    if (-4..16).contains(&exponent) {
        return fixed(mantissa, exponent);
    }

    // The exponent carries its sign and at least two digits: `1e-05`, not `1e-5`.
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.abs())
}

/// A mantissa and an exponent written out with the decimal point in place.
fn fixed(mantissa: &str, exponent: i32) -> String {
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut out = String::new();
    if negative {
        out.push('-');
    }

    // Where the decimal point falls among the digits, counted from the left.
    let point = exponent + 1;
    if point <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-point) as usize));
        out.push_str(&digits);
    } else if (point as usize) >= digits.len() {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', point as usize - digits.len()));
        // repr always leaves a decimal point, so a whole number reads as a float.
        out.push_str(".0");
    } else {
        out.push_str(&digits[..point as usize]);
        out.push('.');
        out.push_str(&digits[point as usize..]);
    }
    out
}

/// The status column.
fn status(code: crate::StatusCode) -> &'static str {
    match code {
        crate::StatusCode::Optimal => "optimal",
        crate::StatusCode::Infeasible => "infeasible",
    }
}

/// One TSV file: a header row, a row per entry, every line ended.
fn tsv(header: &str, rows: impl Iterator<Item = String>) -> String {
    let mut out = String::from(header);
    out.push('\n');
    for row in rows {
        out.push_str(&row);
        out.push('\n');
    }
    out
}

impl FrogReport {
    /// `01_objective.tsv`.
    pub fn objective_tsv(&self) -> String {
        tsv(
            "model\tobjective\tstatus\tvalue",
            self.tables.objective.iter().map(|r| {
                let mut line = String::new();
                let _ = write!(
                    line,
                    "{}\t{}\t{}\t{}",
                    r.model,
                    r.objective,
                    status(r.status),
                    number(r.value)
                );
                line
            }),
        )
    }

    /// `02_fva.tsv`.
    pub fn fva_tsv(&self) -> String {
        tsv(
            "model\tobjective\treaction\tflux\tstatus\tminimum\tmaximum\tfraction_optimum",
            self.tables.fva.iter().map(|r| {
                let mut line = String::new();
                let _ = write!(
                    line,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    r.model,
                    r.objective,
                    r.reaction,
                    number(r.flux),
                    status(r.status),
                    number(r.minimum),
                    number(r.maximum),
                    number(Some(r.fraction_optimum))
                );
                line
            }),
        )
    }

    /// `03_gene_deletion.tsv`.
    pub fn gene_deletion_tsv(&self) -> String {
        tsv(
            "model\tobjective\tgene\tstatus\tvalue",
            self.tables.gene_deletion.iter().map(|r| {
                let mut line = String::new();
                let _ = write!(
                    line,
                    "{}\t{}\t{}\t{}\t{}",
                    r.model,
                    r.objective,
                    r.gene,
                    status(r.status),
                    number(r.value)
                );
                line
            }),
        )
    }

    /// `04_reaction_deletion.tsv`.
    pub fn reaction_deletion_tsv(&self) -> String {
        tsv(
            "model\tobjective\treaction\tstatus\tvalue",
            self.tables.reaction_deletion.iter().map(|r| {
                let mut line = String::new();
                let _ = write!(
                    line,
                    "{}\t{}\t{}\t{}\t{}",
                    r.model,
                    r.objective,
                    r.reaction,
                    status(r.status),
                    number(r.value)
                );
                line
            }),
        )
    }

    /// `metadata.json`, with the id a TSV report carries.
    pub fn metadata_json(&self) -> String {
        let mut metadata = self.metadata.clone();
        metadata.frog_id = metadata.tsv_id();
        serde_json::to_string_pretty(&metadata).unwrap_or_default()
    }

    /// `frog.json`: the whole report as one document.
    pub fn frog_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The report, with the model named as the archive names it.
    ///
    /// The `model` column of every table and the metadata's `model_filename` have to say the
    /// same thing: a FROG report is about one file, and a comparison refuses two reports whose
    /// tables and metadata disagree about which. The engine's tables carry whatever identifier
    /// the caller gave them - often the SBML document's own `id`, which is not the archive's
    /// name for it - so an archive stamps the name it is actually using rather than hoping the
    /// caller passed it.
    pub fn named(&self, filename: &str) -> FrogReport {
        let mut report = self.clone();
        report.metadata.model_filename = filename.to_string();
        for row in &mut report.tables.objective {
            row.model = filename.to_string();
        }
        for row in &mut report.tables.fva {
            row.model = filename.to_string();
        }
        for row in &mut report.tables.gene_deletion {
            row.model = filename.to_string();
        }
        for row in &mut report.tables.reaction_deletion {
            row.model = filename.to_string();
        }
        report
    }

    /// Every file of a report held as TSV, by filename.
    ///
    /// This is what goes into one curator's directory of an archive. `frog.json` is not in it:
    /// it is the same report in another spelling, and an archive that carries both declares
    /// them separately.
    pub fn files(&self) -> Vec<(&'static str, String)> {
        vec![
            (files::METADATA, self.metadata_json()),
            (files::OBJECTIVE, self.objective_tsv()),
            (files::FVA, self.fva_tsv()),
            (files::GENE_DELETION, self.gene_deletion_tsv()),
            (files::REACTION_DELETION, self.reaction_deletion_tsv()),
        ]
    }

    /// A report read from one JSON document.
    pub fn from_json(text: &str) -> Result<FrogReport, ReportError> {
        serde_json::from_str(text).map_err(|e| ReportError::Malformed {
            file: files::FROG_JSON.to_string(),
            reason: e.to_string(),
        })
    }

    /// A report read from the files of one directory.
    ///
    /// `file` is asked for each name and answers its text, or nothing when the directory does
    /// not hold it. Taking a lookup rather than a path is what lets this run in a browser,
    /// where there is no filesystem to read from.
    pub fn from_files(
        mut file: impl FnMut(&str) -> Option<String>,
    ) -> Result<FrogReport, ReportError> {
        let read = |file: &mut dyn FnMut(&str) -> Option<String>, name: &str| {
            file(name).ok_or_else(|| ReportError::Missing(name.to_string()))
        };

        let metadata_text = read(&mut file, files::METADATA)?;
        let metadata: FrogMetadata =
            serde_json::from_str(&metadata_text).map_err(|e| ReportError::Malformed {
                file: files::METADATA.to_string(),
                reason: e.to_string(),
            })?;

        let objective = parse_objective(&read(&mut file, files::OBJECTIVE)?)?;
        let fva = parse_fva(&read(&mut file, files::FVA)?)?;
        let gene_deletion = parse_gene_deletion(&read(&mut file, files::GENE_DELETION)?)?;
        let reaction_deletion =
            parse_reaction_deletion(&read(&mut file, files::REACTION_DELETION)?)?;

        Ok(FrogReport {
            metadata,
            tables: FrogTables {
                objective,
                fva,
                reaction_deletion,
                gene_deletion,
            },
        })
    }
}

/// The rows of a TSV, as fields, without the header.
fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').collect())
}

/// A field, or the empty string when the row is short.
fn at<'a>(fields: &[&'a str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

/// A number column: an empty field is a value the solver did not give.
fn parse_number(field: &str) -> Option<f64> {
    let trimmed = field.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed {
        "inf" | "Infinity" => Some(f64::INFINITY),
        "-inf" | "-Infinity" => Some(f64::NEG_INFINITY),
        _ => trimmed.parse().ok(),
    }
}

/// A status column. Anything that is not `optimal` is infeasible, which is the format's own
/// collapse rather than a guess made here.
fn parse_status(field: &str) -> crate::StatusCode {
    if field.trim() == "optimal" {
        crate::StatusCode::Optimal
    } else {
        crate::StatusCode::Infeasible
    }
}

fn parse_objective(text: &str) -> Result<Vec<FrogObjective>, ReportError> {
    Ok(rows(text)
        .map(|f| FrogObjective {
            model: at(&f, 0).to_string(),
            objective: at(&f, 1).to_string(),
            status: parse_status(at(&f, 2)),
            value: parse_number(at(&f, 3)),
        })
        .collect())
}

fn parse_fva(text: &str) -> Result<Vec<FrogFvaSingle>, ReportError> {
    Ok(rows(text)
        .map(|f| FrogFvaSingle {
            model: at(&f, 0).to_string(),
            objective: at(&f, 1).to_string(),
            reaction: at(&f, 2).to_string(),
            flux: parse_number(at(&f, 3)),
            status: parse_status(at(&f, 4)),
            minimum: parse_number(at(&f, 5)),
            maximum: parse_number(at(&f, 6)),
            fraction_optimum: parse_number(at(&f, 7)).unwrap_or(1.0),
        })
        .collect())
}

fn parse_gene_deletion(text: &str) -> Result<Vec<FrogGeneDeletion>, ReportError> {
    Ok(rows(text)
        .map(|f| FrogGeneDeletion {
            model: at(&f, 0).to_string(),
            objective: at(&f, 1).to_string(),
            gene: at(&f, 2).to_string(),
            status: parse_status(at(&f, 3)),
            value: parse_number(at(&f, 4)),
        })
        .collect())
}

fn parse_reaction_deletion(text: &str) -> Result<Vec<FrogReactionDeletion>, ReportError> {
    Ok(rows(text)
        .map(|f| FrogReactionDeletion {
            model: at(&f, 0).to_string(),
            objective: at(&f, 1).to_string(),
            reaction: at(&f, 2).to_string(),
            status: parse_status(at(&f, 3)),
            value: parse_number(at(&f, 4)),
        })
        .collect())
}
