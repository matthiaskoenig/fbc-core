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
    let (path, request) = match Cli::parse().command.parts() {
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
