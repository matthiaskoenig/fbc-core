//! The fbc-core command line.
//!
//! One subcommand per algorithm, each writing the contract's [`Response`] as JSON to standard
//! output. The exit status says which kind of answer it is: 0 for a result, 1 for a refusal.
//! A refusal's reason goes to standard error as well, because a person running this reads the
//! terminal and a script reads the JSON, and neither should have to read the other's channel.
//!
//! Nothing here analyses anything. The request is built from the flags, handed to
//! [`fbc_core_abi::run_json`] as text, and the answer is printed; the command line is one
//! caller of that contract among three, and it gets no privileges the others do not have.

use clap::{Parser, Subcommand};
use fbc_core_abi::{ABI_VERSION, Outcome, Response, run_json};
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "fbc-core",
    version,
    about = "FROG curation of an SBML fbc model: the four tables, and each analysis on its own"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// A FROG report of the model, written as a COMBINE archive.
    Archive {
        /// The SBML document to analyse.
        model: PathBuf,
        /// Where to write the archive.
        #[arg(short, long)]
        output: PathBuf,
        /// The fraction of the optimum the objective is held at in the variability table.
        #[arg(long, default_value_t = 1.0)]
        fraction: f64,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
        /// The day the report is dated, as `YYYY-MM-DD`. Today unless given.
        #[arg(long)]
        date: Option<String>,
        /// The directory the report goes in, under `./FROG`.
        #[arg(long, default_value = "fbc-core")]
        key: String,
    },
    /// What the model holds: the rows each table will have, without solving anything.
    Describe {
        /// The SBML document to read.
        model: PathBuf,
    },
    /// All four FROG tables of the model.
    Frog {
        /// The SBML document to analyse.
        model: PathBuf,
        /// The fraction of the optimum the objective is held at in the variability table.
        #[arg(long, default_value_t = 1.0)]
        fraction: f64,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
    },
    /// Flux balance analysis of every objective, or of the one named.
    Fba {
        /// The SBML document to analyse.
        model: PathBuf,
        /// The `fbc:id` of the objective; the model's active one by default.
        #[arg(long)]
        objective: Option<String>,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
    },
    /// Flux variability of a subset of reactions, or of every reaction.
    Fva {
        /// The SBML document to analyse.
        model: PathBuf,
        /// The `fbc:id` of the objective; the model's active one by default.
        #[arg(long)]
        objective: Option<String>,
        /// The fraction of the optimum the objective is held at.
        #[arg(long, default_value_t = 1.0)]
        fraction: f64,
        /// A reaction to analyse; repeat for more. Every reaction by default.
        #[arg(long = "reaction", value_name = "REACTION")]
        reactions: Vec<String>,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
    },
    /// Single deletion of a subset of reactions, or of every reaction.
    ReactionDeletion {
        /// The SBML document to analyse.
        model: PathBuf,
        /// The `fbc:id` of the objective; the model's active one by default.
        #[arg(long)]
        objective: Option<String>,
        /// A reaction to delete; repeat for more. Every reaction by default.
        #[arg(long = "reaction", value_name = "REACTION")]
        reactions: Vec<String>,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
    },
    /// Single deletion of a subset of gene products, or of every gene product.
    GeneDeletion {
        /// The SBML document to analyse.
        model: PathBuf,
        /// The `fbc:id` of the objective; the model's active one by default.
        #[arg(long)]
        objective: Option<String>,
        /// A gene product to delete; repeat for more. Every gene product by default.
        #[arg(long = "gene", value_name = "GENE")]
        genes: Vec<String>,
        /// Solve in exact rational arithmetic rather than floating point.
        #[arg(long)]
        exact: bool,
    },
}

impl Command {
    /// The document to read, and the request to ask of it.
    ///
    /// The only thing checked here is that a number the person typed is a number at all: the
    /// range of `--fraction` belongs to the contract, which every binding passes through, but a
    /// non-finite float has no JSON literal and `serde_json` writes it as `null`, so a request
    /// carrying one would reach the contract as a missing field and be reported as a fault of
    /// the request rather than of the flag.
    fn parts(self) -> Result<(PathBuf, Value), String> {
        match self {
            // The archive command does not go through the algorithm contract: it writes bytes,
            // and `main` handles it before this.
            Command::Archive { .. } => {
                unreachable!("the archive command is handled before the request is built")
            }
            Command::Describe { model } => Ok((model, json!({ "algorithm": "describe" }))),
            Command::Frog {
                model,
                fraction,
                exact,
            } => Ok((
                model,
                json!({
                    "algorithm": "frog",
                    "fraction_of_optimum": finite(fraction)?,
                    "mode": mode(exact),
                }),
            )),
            Command::Fba {
                model,
                objective,
                exact,
            } => Ok((
                model,
                json!({ "algorithm": "fba", "objective": objective, "mode": mode(exact) }),
            )),
            Command::Fva {
                model,
                objective,
                fraction,
                reactions,
                exact,
            } => Ok((
                model,
                json!({
                    "algorithm": "fva",
                    "objective": objective,
                    "fraction_of_optimum": finite(fraction)?,
                    "reactions": subset(reactions),
                    "mode": mode(exact),
                }),
            )),
            Command::ReactionDeletion {
                model,
                objective,
                reactions,
                exact,
            } => Ok((
                model,
                json!({
                    "algorithm": "reaction_deletion",
                    "objective": objective,
                    "reactions": subset(reactions),
                    "mode": mode(exact),
                }),
            )),
            Command::GeneDeletion {
                model,
                objective,
                genes,
                exact,
            } => Ok((
                model,
                json!({
                    "algorithm": "gene_deletion",
                    "objective": objective,
                    "genes": subset(genes),
                    "mode": mode(exact),
                }),
            )),
        }
    }
}

/// A `--fraction` which is a number, so that the contract sees the value rather than a `null`.
fn finite(fraction: f64) -> Result<f64, String> {
    if fraction.is_finite() {
        Ok(fraction)
    } else {
        Err(format!(
            "--fraction is {fraction}, and it has to be a number from 0 to 1"
        ))
    }
}

fn mode(exact: bool) -> &'static str {
    if exact { "exact" } else { "float" }
}

/// A repeated flag that was never given means the whole model, which the contract spells `null`.
fn subset(names: Vec<String>) -> Option<Vec<String>> {
    (!names.is_empty()).then_some(names)
}

fn main() -> ExitCode {
    let command = Cli::parse().command;
    if let Command::Archive {
        model,
        output,
        fraction,
        exact,
        date,
        key,
    } = command
    {
        return archive(&model, &output, fraction, exact, date, &key);
    }

    let (path, request) = match command.parts() {
        Ok(parts) => parts,
        Err(message) => return report(&refusal(message)),
    };
    let answer = match std::fs::read_to_string(&path) {
        Ok(text) => run_json(&text, &request.to_string()),
        // the file is this program's to read, so its failure is reported in the contract's own
        // shape rather than as a different kind of answer
        Err(e) => refusal(format!(
            "the model file {} could not be read: {e}",
            path.display()
        )),
    };
    report(&answer)
}

/// Writes a FROG report of the model as a COMBINE archive.
///
/// The tables come from the engine and so does the archive: where each file goes, which entry
/// is the master and what declares it are decisions this program does not make, so that an
/// archive from the command line, from Python and from a browser are the same archive.
fn archive(
    model_path: &std::path::Path,
    output: &std::path::Path,
    fraction: f64,
    exact: bool,
    date: Option<String>,
    key: &str,
) -> ExitCode {
    let fraction = match finite(fraction) {
        Ok(f) => f,
        Err(message) => return report(&refusal(message)),
    };
    let text = match std::fs::read_to_string(model_path) {
        Ok(text) => text,
        Err(e) => {
            return report(&refusal(format!(
                "the model file {} could not be read: {e}",
                model_path.display()
            )));
        }
    };

    // The archive names the model after the file it came from, which is what a FROG report is
    // about: not the document's own identifier, which need not be a filename at all.
    let filename = model_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "model.xml".to_string());

    let request = json!({
        "algorithm": "frog",
        "fraction_of_optimum": fraction,
        "mode": mode(exact),
    });
    let answer = run_json(&text, &request.to_string());
    let value: Value = match serde_json::from_str(&answer) {
        Ok(v) => v,
        Err(e) => return report(&refusal(format!("the answer could not be read: {e}"))),
    };
    let Some(tables) = value["result"].get("ok") else {
        return report(&answer);
    };

    let spec = json!({
        "filename": filename,
        "model": text,
        "reports": [{
            "key": key,
            "metadata": {
                "frog_version": "0.0.2",
                "model_filename": filename,
                "model_md5": fbc_core_omex::md5_of(text.as_bytes()),
                "model_sha256": fbc_core_omex::sha256_of(text.as_bytes()),
                "frog_id": key,
                "frog_date": date.unwrap_or_else(today),
                "software": {
                    "frog": {
                        "name": "fbc-core",
                        "version": env!("CARGO_PKG_VERSION"),
                        "url": "https://github.com/matthiaskoenig/fbc-core",
                    },
                    "solver": {
                        "name": env!("FBC_CORE_SOLVER"),
                        "version": env!("FBC_CORE_SOLVER_VERSION"),
                    },
                },
                "environment": std::env::consts::OS,
            },
            "objective": tables["objective"],
            "fva": tables["fva"],
            "reaction_deletion": tables["reaction_deletion"],
            "gene_deletion": tables["gene_deletion"],
        }],
    });

    let bytes = match fbc_core_abi::archive::write(&spec.to_string()) {
        Ok(bytes) => bytes,
        Err(message) => return report(&refusal(message)),
    };
    match std::fs::write(output, &bytes) {
        Ok(()) => {
            let _ = put(
                &mut std::io::stdout(),
                &format!("{} ({} bytes)", output.display(), bytes.len()),
            );
            ExitCode::SUCCESS
        }
        Err(e) => report(&refusal(format!(
            "the archive could not be written to {}: {e}",
            output.display()
        ))),
    }
}

/// Today, as the metadata schema writes a date.
///
/// The clock is the command line's to reach, never the engine's: the wasm module has none, and
/// a report's date is a parameter there.
fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds / 86_400;
    // Days since 1970-01-01 to a civil date, by Howard Hinnant's algorithm.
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

/// A failure of this program, in the shape the contract gives every other failure.
fn refusal(message: String) -> String {
    let response = Response {
        abi_version: ABI_VERSION,
        result: Outcome::Error { message },
    };
    serde_json::to_string(&response).unwrap_or_else(|_| {
        format!(r#"{{"abi_version":{ABI_VERSION},"result":{{"error":{{"message":"the model file could not be read"}}}}}}"#)
    })
}

/// Writes a line, treating a reader which stopped as the end rather than as a failure.
///
/// A FROG report is about a megabyte of JSON, so reading it through `head`, or in `less` and
/// quitting, is the ordinary way to look at it. Rust ignores SIGPIPE, so the write fails with
/// `BrokenPipe` instead, and `println!` turns that into a panic: the person would get a panic
/// trace and exit 101, which is neither of the two statuses this program's contract defines.
fn put(stream: &mut impl Write, line: &str) -> std::io::Result<()> {
    match writeln!(stream, "{line}") {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// Writes the answer, and gives the exit status that says what kind of answer it is.
fn report(answer: &str) -> ExitCode {
    let value = serde_json::from_str::<Value>(answer).unwrap_or_else(|_| {
        // unreachable: every answer here is written by serde_json. Carried through as a string
        // rather than swallowed, so that a caller sees whatever was produced.
        Value::String(answer.to_string())
    });
    let pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| answer.to_string());
    if let Err(e) = put(&mut std::io::stdout(), &pretty) {
        let _ = put(
            &mut std::io::stderr(),
            &format!("the answer could not be written: {e}"),
        );
        return ExitCode::FAILURE;
    }
    match value["result"].get("error") {
        Some(error) => {
            let _ = put(
                &mut std::io::stderr(),
                error["message"].as_str().unwrap_or("the request failed"),
            );
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}
