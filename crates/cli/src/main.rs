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
    fn parts(self) -> (PathBuf, Value) {
        match self {
            Command::Frog {
                model,
                fraction,
                exact,
            } => (
                model,
                json!({
                    "algorithm": "frog",
                    "fraction_of_optimum": fraction,
                    "mode": mode(exact),
                }),
            ),
            Command::Fba {
                model,
                objective,
                exact,
            } => (
                model,
                json!({ "algorithm": "fba", "objective": objective, "mode": mode(exact) }),
            ),
            Command::Fva {
                model,
                objective,
                fraction,
                reactions,
                exact,
            } => (
                model,
                json!({
                    "algorithm": "fva",
                    "objective": objective,
                    "fraction_of_optimum": fraction,
                    "reactions": subset(reactions),
                    "mode": mode(exact),
                }),
            ),
            Command::ReactionDeletion {
                model,
                objective,
                reactions,
                exact,
            } => (
                model,
                json!({
                    "algorithm": "reaction_deletion",
                    "objective": objective,
                    "reactions": subset(reactions),
                    "mode": mode(exact),
                }),
            ),
            Command::GeneDeletion {
                model,
                objective,
                genes,
                exact,
            } => (
                model,
                json!({
                    "algorithm": "gene_deletion",
                    "objective": objective,
                    "genes": subset(genes),
                    "mode": mode(exact),
                }),
            ),
        }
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
    let (path, request) = Cli::parse().command.parts();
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

/// Writes the answer, and gives the exit status that says what kind of answer it is.
fn report(answer: &str) -> ExitCode {
    let Ok(value) = serde_json::from_str::<Value>(answer) else {
        // unreachable: every answer here is written by serde_json. Printed raw rather than
        // swallowed, so that a caller sees whatever was produced.
        println!("{answer}");
        return ExitCode::FAILURE;
    };
    let pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| answer.to_string());
    println!("{pretty}");
    match value["result"].get("error") {
        Some(error) => {
            eprintln!(
                "{}",
                error["message"].as_str().unwrap_or("the request failed")
            );
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}
