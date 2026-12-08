//! The JSON contract of fbc-core.
//!
//! One shape of request and one shape of answer, shared by the command line, the Python
//! extension and the wasm module, so that the three cannot disagree about what an answer looks
//! like. [`run_json`] is the whole contract as a single call: text in, text out, and never a
//! panic for anything a caller can write.
//!
//! # What a caller may name
//!
//! Reactions, genes and objectives are named by **identifier, never by index**. An index that is
//! out of range panics in the engine, as an index does in Rust; a panic is an abort in a Python
//! extension and a trap in a wasm module, which would take the interpreter or the module down
//! with it. Naming things by identifier means a bad name is an [`Outcome::Error`] with the name
//! in it, and the panicking path is not reachable from here.
//!
//! # Numbers this contract cannot represent
//!
//! JSON has neither a non-finite float nor a rational. An infinite flux bound is legitimate -
//! a reaction free in one direction has one - and the exact mode's optimum is a ratio of two
//! integers that no JSON number can hold. Both are decided here, once: a non-finite number is
//! written as `null`, and the exact optimum travels as a `"numerator/denominator"` string in its
//! own field beside the float.

use fbc_core_algorithms::{
    DeletionRow, FbaResult, FvaRow, Mode, Status, fba_all_with, fva_with, gene_deletion_with,
    reaction_deletion_with,
};
use fbc_core_frog::{FrogTables, tables_with};
use fbc_core_model::FbcModel;
pub mod archive;

/// The solver compiled in, and its version, for a binding that states them without asking.
pub use fbc_core::{SOLVER, SOLVER_VERSION};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The version of this contract. A caller reads it to know what the other fields mean.
pub const ABI_VERSION: u32 = 1;

/// What a caller asks for.
///
/// `objective` names an objective by its `fbc:id`; left out, the model's active objective is
/// used. `reactions` and `genes` name a subset; left out, the whole model is analysed. `mode` is
/// `"float"` unless it says otherwise, so the exact mode is opt-in on every call.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "algorithm", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Flux balance analysis of every objective, or of the one named.
    Fba {
        #[serde(default)]
        objective: Option<String>,
        #[serde(default)]
        mode: Mode,
    },
    /// Flux variability of a subset, or of every reaction.
    Fva {
        #[serde(default)]
        objective: Option<String>,
        #[serde(default = "one")]
        fraction_of_optimum: f64,
        #[serde(default)]
        reactions: Option<Vec<String>>,
        #[serde(default)]
        mode: Mode,
    },
    /// Single reaction deletion over a subset, or over every reaction.
    ReactionDeletion {
        #[serde(default)]
        objective: Option<String>,
        #[serde(default)]
        reactions: Option<Vec<String>>,
        #[serde(default)]
        mode: Mode,
    },
    /// Single gene deletion over a subset, or over every gene product.
    GeneDeletion {
        #[serde(default)]
        objective: Option<String>,
        #[serde(default)]
        genes: Option<Vec<String>>,
        #[serde(default)]
        mode: Mode,
    },
    /// What the model holds, without solving anything.
    ///
    /// A caller that means to split a table across workers has to know which rows the engine
    /// will report, and asking it is the only way to be sure: a caller reading the document
    /// itself could miss a row, and a FROG report missing a row is not a report. This costs
    /// one read of the document and no linear programme.
    Describe {},
    /// What the engine is: its version, its solver's, and the record a report of it carries.
    ///
    /// The only request that needs no document. A FROG report names the software that produced
    /// it and the solver that software used, each with a version, and a binding asks here rather
    /// than keeping its own copy of either.
    About {},
    /// All four FROG tables, over the whole model.
    Frog {
        #[serde(default = "one")]
        fraction_of_optimum: f64,
        #[serde(default)]
        mode: Mode,
    },
}

fn one() -> f64 {
    1.0
}

/// The answer, which is this shape whether the request succeeded or not.
#[derive(Debug, Clone, Serialize)]
pub struct Response {
    /// Always [`ABI_VERSION`].
    pub abi_version: u32,
    /// What came of it.
    pub result: Outcome,
}

/// Either the algorithm's own result, or why there is not one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The algorithm's result, serialised as its own type.
    Ok(Value),
    /// Why there is no result. Every failure reaches a caller this way.
    Error {
        /// What went wrong, in words, naming whatever the caller got wrong.
        message: String,
    },
}

impl Response {
    fn error(message: impl Into<String>) -> Response {
        Response {
            abi_version: ABI_VERSION,
            result: Outcome::Error {
                message: message.into(),
            },
        }
    }

    fn ok(value: Value) -> Response {
        Response {
            abi_version: ABI_VERSION,
            result: Outcome::Ok(value),
        }
    }
}

/// Reads the document, runs the request, and answers.
///
/// Every failure - a document the reader refuses, a name no element has, an algorithm with no
/// optimum - is an [`Outcome::Error`]. This returns no `Result` and panics for nothing a caller
/// can write, which is what makes it safe to put behind a foreign function boundary.
pub fn run(model_text: &str, request: &Request) -> Response {
    if let Request::About {} = request {
        return Response::ok(about_json());
    }
    let document = match sbmlsim_sbml::read(model_text) {
        Ok(d) => d,
        Err(e) => return Response::error(format!("the document could not be read: {e}")),
    };
    let model = match FbcModel::from_sbml(&document.model) {
        Ok(m) => m,
        Err(e) => return Response::error(format!("the model could not be built: {e}")),
    };
    let model_id = document.model.id.clone().unwrap_or_default();

    match dispatch(&model, &model_id, request) {
        Ok(v) => Response::ok(v),
        Err(message) => Response::error(message),
    }
}

/// The whole contract as one call: the request as JSON text, the answer as JSON text.
///
/// A request that is not JSON, or not a request, is an error in the answer rather than a
/// failure of the call.
pub fn run_json(model_text: &str, request_json: &str) -> String {
    let response = match serde_json::from_str::<Request>(request_json) {
        Ok(request) => run(model_text, &request),
        Err(e) => Response::error(format!("the request could not be read: {e}")),
    };
    // the response is plain data over finite numbers, so this cannot fail; if it ever does, the
    // caller still gets the shape it was promised
    serde_json::to_string(&response).unwrap_or_else(|e| {
        format!(
            r#"{{"abi_version":{ABI_VERSION},"result":{{"error":{{"message":"the answer could not be written: {}"}}}}}}"#,
            e.to_string().replace('"', "'")
        )
    })
}

/// Resolves the names a request carries and runs the algorithm.
fn dispatch(model: &FbcModel, model_id: &str, request: &Request) -> Result<Value, String> {
    match request {
        Request::About {} => Ok(about_json()),
        Request::Describe {} => Ok(describe_json(model, model_id)),
        Request::Fba { objective, mode } => {
            let rows = match objective {
                None => fba_all_with(model, *mode),
                Some(name) => vec![fbc_core_algorithms::fba_with(
                    model,
                    objective_index(model, name)?,
                    *mode,
                )],
            };
            Ok(Value::Array(rows.iter().map(fba_json).collect()))
        }
        Request::Fva {
            objective,
            fraction_of_optimum,
            reactions,
            mode,
        } => {
            let fraction = fbc_core_algorithms::fraction_of_optimum(*fraction_of_optimum)?;
            let o = active_or(model, objective)?;
            let subset = reaction_subset(model, reactions)?;
            let rows = fva_with(model, o, fraction, &subset, *mode);
            Ok(Value::Array(rows.iter().map(fva_json).collect()))
        }
        Request::ReactionDeletion {
            objective,
            reactions,
            mode,
        } => {
            let o = active_or(model, objective)?;
            let subset = reaction_subset(model, reactions)?;
            let rows = reaction_deletion_with(model, o, &subset, *mode);
            Ok(Value::Array(rows.iter().map(deletion_json).collect()))
        }
        Request::GeneDeletion {
            objective,
            genes,
            mode,
        } => {
            let o = active_or(model, objective)?;
            let subset = gene_subset(model, genes)?;
            let rows = gene_deletion_with(model, o, &subset, *mode);
            Ok(Value::Array(rows.iter().map(deletion_json).collect()))
        }
        Request::Frog {
            fraction_of_optimum,
            mode,
        } => {
            let tables = tables_with(
                model,
                model_id,
                fbc_core_algorithms::fraction_of_optimum(*fraction_of_optimum)?,
                *mode,
            );
            Ok(frog_json(&tables))
        }
    }
}

/// The answer to [`Request::About`].
fn about_json() -> Value {
    json!({
        "version": fbc_core::VERSION,
        "solver": fbc_core::SOLVER,
        "solver_version": fbc_core::SOLVER_VERSION,
        "abi_version": ABI_VERSION,
        "frog_version": fbc_core::FROG_VERSION,
        "software": fbc_core::software(),
    })
}

/// The index of the named objective, or the model's active one.
fn active_or(model: &FbcModel, objective: &Option<String>) -> Result<usize, String> {
    match objective {
        Some(name) => objective_index(model, name),
        None => Ok(model.active_objective),
    }
}

fn objective_index(model: &FbcModel, name: &str) -> Result<usize, String> {
    model
        .objectives
        .iter()
        .position(|o| o.id == name)
        .ok_or_else(|| format!("the model has no objective {name}"))
}

/// Every named reaction as an index, or every reaction of the model.
fn reaction_subset(model: &FbcModel, names: &Option<Vec<String>>) -> Result<Vec<usize>, String> {
    match names {
        None => Ok((0..model.reactions.len()).collect()),
        Some(names) => names
            .iter()
            .map(|n| {
                model
                    .reaction_index(n)
                    .ok_or_else(|| format!("the model has no reaction {n}"))
            })
            .collect(),
    }
}

/// Every named gene product as an index, or every gene product of the model.
fn gene_subset(model: &FbcModel, names: &Option<Vec<String>>) -> Result<Vec<usize>, String> {
    match names {
        None => Ok((0..model.gene_products.len()).collect()),
        Some(names) => names
            .iter()
            .map(|n| {
                model
                    .gene_index(n)
                    .ok_or_else(|| format!("the model has no gene product {n}"))
            })
            .collect(),
    }
}

/// A number JSON can hold: a non-finite one becomes `null`.
///
/// This is the one place the decision is made. An infinite flux bound is legitimate, and
/// `serde_json` has no literal for it; `null` is what a caller reads as "not a number here".
fn number(v: Option<f64>) -> Value {
    match v {
        Some(x) if x.is_finite() => {
            serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
        }
        _ => Value::Null,
    }
}

/// The solver's own words for what came of a solve.
fn status(s: &Status) -> Value {
    Value::String(match s {
        Status::Optimal => "optimal".to_string(),
        Status::Infeasible => "infeasible".to_string(),
        Status::Unbounded => "unbounded".to_string(),
        Status::Other(m) => m.clone(),
    })
}

/// What the model holds: the names of every row each table will have.
///
/// The lists are in document order, which is the order the tables come back in, so a caller
/// can split them into contiguous pieces and put the answers back together by position.
///
/// `reactions` is the row list of the variability and reaction deletion tables; `genes` of the
/// gene deletion table; `objectives` of the objective table. Counting them is what tells a
/// caller how much work a run is before any of it has been done.
fn describe_json(model: &FbcModel, model_id: &str) -> Value {
    serde_json::json!({
        "model": model_id,
        "reactions": model.reactions,
        "genes": model.gene_products.iter().map(|g| &g.id).collect::<Vec<_>>(),
        "objectives": model.objectives.iter().map(|o| &o.id).collect::<Vec<_>>(),
        "active_objective": model.objectives[model.active_objective].id,
        // The problem's own size, which is what makes one row of one model cost what it does.
        "species": model.species.len(),
    })
}

fn fba_json(r: &FbaResult) -> Value {
    serde_json::json!({
        "objective_id": r.objective_id,
        "status": status(&r.status),
        "value": number(r.value),
        "exact_value": r.exact_value,
        "fluxes": r.fluxes.iter().map(|&f| number(Some(f))).collect::<Vec<_>>(),
    })
}

fn fva_json(r: &FvaRow) -> Value {
    serde_json::json!({
        "reaction": r.reaction,
        "flux": number(r.flux),
        "status": status(&r.status),
        "minimum": number(r.minimum),
        "maximum": number(r.maximum),
    })
}

fn deletion_json(r: &DeletionRow) -> Value {
    serde_json::json!({
        "id": r.id,
        "status": status(&r.status),
        "value": number(r.value),
    })
}

/// The four FROG tables.
///
/// `serde_json::to_value` of [`FrogTables`] would fail on a non-finite number, so the rows go
/// through [`number`] like every other number in this contract.
fn frog_json(t: &FrogTables) -> Value {
    serde_json::json!({
        "objective": t.objective.iter().map(|r| serde_json::json!({
            "model": r.model, "objective": r.objective,
            "status": r.status, "value": number(r.value),
        })).collect::<Vec<_>>(),
        "fva": t.fva.iter().map(|r| serde_json::json!({
            "model": r.model, "objective": r.objective, "reaction": r.reaction,
            "flux": number(r.flux), "status": r.status,
            "minimum": number(r.minimum), "maximum": number(r.maximum),
            "fraction_optimum": number(Some(r.fraction_optimum)),
        })).collect::<Vec<_>>(),
        "reaction_deletion": t.reaction_deletion.iter().map(|r| serde_json::json!({
            "model": r.model, "objective": r.objective, "reaction": r.reaction,
            "status": r.status, "value": number(r.value),
        })).collect::<Vec<_>>(),
        "gene_deletion": t.gene_deletion.iter().map(|r| serde_json::json!({
            "model": r.model, "objective": r.objective, "gene": r.gene,
            "status": r.status, "value": number(r.value),
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The non-finite guard, which no model can reach today and which exists anyway.
    ///
    /// An absent flux bound is read as infinite, so an infinite number does live in the model;
    /// it reaches the answer only as the `None` of a solve without an optimum, never as a float.
    /// This pins the guard directly, because a test through a model cannot.
    #[test]
    fn a_number_json_cannot_hold_becomes_null() {
        assert_eq!(number(Some(f64::INFINITY)), Value::Null);
        assert_eq!(number(Some(f64::NEG_INFINITY)), Value::Null);
        assert_eq!(number(Some(f64::NAN)), Value::Null);
        assert_eq!(number(None), Value::Null);
        assert_eq!(number(Some(0.0)), serde_json::json!(0.0));
        assert_eq!(number(Some(-1.5)), serde_json::json!(-1.5));
    }

    #[test]
    fn the_status_of_a_solve_carries_the_solvers_own_words() {
        assert_eq!(status(&Status::Optimal), Value::String("optimal".into()));
        assert_eq!(
            status(&Status::Other("iteration limit".into())),
            Value::String("iteration limit".into())
        );
    }
}
