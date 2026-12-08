//! The four tables of a FROG report, as plain data.
//!
//! `fbc-core` produces the numbers; the format stays in Python. Nothing here writes a file or
//! builds a COMBINE archive. The field names and their serialised spelling match
//! `src/fbc_curation/frog.py` of `fbc_curation` exactly, so nothing has to be translated on the
//! way in.
//!
//! The FROG `StatusCode` has exactly two values. Every outcome that is not optimal - infeasible,
//! unbounded, a limit, numerical trouble - is reported as `infeasible` with an empty value, and
//! no third status is invented.
//!
//! That collapse loses information the specification asks to keep: which of those it really was,
//! and the certificate when there is one. [`tables`] discards it, and **this crate has no log**:
//! a library that picks a logging sink picks it for every caller, so the sink belongs to the
//! command line and the bindings rather than here. What is not lost is the way to get it - the
//! functions of `fbc-core-algorithms` return [`Status`] itself, whose `Other` variant carries
//! the solver's own message, and `Lp::certify_infeasible` gives the Farkas multipliers. A
//! caller that needs the distinction calls those instead of [`tables`].

pub mod report;

pub use report::{FrogMetadata, FrogReport, ReportError, Tool, files};

use fbc_core_algorithms::{
    Mode, Status, fba_all_with, fva_with, gene_deletion_with, reaction_deletion_with,
};
use fbc_core_model::FbcModel;
use serde::{Deserialize, Serialize};

/// The status of a row, as FROG spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusCode {
    /// An optimal solution was found.
    Optimal,
    /// There is no value to report.
    Infeasible,
}

/// The FROG status of a solver outcome.
pub fn status_code(status: &Status) -> StatusCode {
    match status {
        Status::Optimal => StatusCode::Optimal,
        _ => StatusCode::Infeasible,
    }
}

/// A row of `01_objective.tsv`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogObjective {
    /// The model's identifier.
    pub model: String,
    /// The objective's identifier.
    pub objective: String,
    /// The status of the solve.
    pub status: StatusCode,
    /// The objective value, or `None`.
    pub value: Option<f64>,
}

/// A row of `02_fva.tsv`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogFvaSingle {
    /// The model's identifier.
    pub model: String,
    /// The objective's identifier.
    pub objective: String,
    /// The reaction's identifier.
    pub reaction: String,
    /// Its flux in the optimal solution.
    pub flux: Option<f64>,
    /// The status of the row.
    pub status: StatusCode,
    /// The least flux it can carry.
    pub minimum: Option<f64>,
    /// The greatest flux it can carry.
    pub maximum: Option<f64>,
    /// The fraction of the optimum the objective was held at.
    pub fraction_optimum: f64,
}

/// A row of `04_reaction_deletion.tsv`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogReactionDeletion {
    /// The model's identifier.
    pub model: String,
    /// The objective's identifier.
    pub objective: String,
    /// The reaction deleted.
    pub reaction: String,
    /// The status of the solve.
    pub status: StatusCode,
    /// The objective value with it deleted, or `None`.
    pub value: Option<f64>,
}

/// A row of `03_gene_deletion.tsv`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogGeneDeletion {
    /// The model's identifier.
    pub model: String,
    /// The objective's identifier.
    pub objective: String,
    /// The gene product deleted.
    pub gene: String,
    /// The status of the solve.
    pub status: StatusCode,
    /// The objective value with it deleted, or `None`.
    pub value: Option<f64>,
}

/// The four tables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrogTables {
    /// One row per objective of the model.
    pub objective: Vec<FrogObjective>,
    /// One row per reaction, per objective.
    pub fva: Vec<FrogFvaSingle>,
    /// One row per reaction, per objective.
    pub reaction_deletion: Vec<FrogReactionDeletion>,
    /// One row per gene product, per objective.
    pub gene_deletion: Vec<FrogGeneDeletion>,
}

/// Runs every algorithm over every objective and collects the four tables.
///
/// `model_id` is what goes in the `model` column: the report names the model, and the document's
/// own identifier is not always what the archive calls it.
pub fn tables(model: &FbcModel, model_id: &str, fraction_of_optimum: f64) -> FrogTables {
    tables_with(model, model_id, fraction_of_optimum, Mode::Float)
}

/// The four tables in the given arithmetic. See [`tables`].
///
/// [`Mode::Exact`] is the alternative mode. The tables keep exactly the shape they have in the
/// float mode, because their field names and types are what `frog.py` fixes; what changes is
/// that every number in them is the correctly rounded value of the true optimum.
pub fn tables_with(
    model: &FbcModel,
    model_id: &str,
    fraction_of_optimum: f64,
    mode: Mode,
) -> FrogTables {
    let all_reactions: Vec<usize> = (0..model.reactions.len()).collect();
    let all_genes: Vec<usize> = (0..model.gene_products.len()).collect();

    let objective = fba_all_with(model, mode)
        .into_iter()
        .map(|r| FrogObjective {
            model: model_id.to_string(),
            objective: r.objective_id,
            status: status_code(&r.status),
            value: r.value,
        })
        .collect();

    let mut fva_rows = Vec::new();
    let mut reaction_rows = Vec::new();
    let mut gene_rows = Vec::new();
    for (o, obj) in model.objectives.iter().enumerate() {
        for row in fva_with(model, o, fraction_of_optimum, &all_reactions, mode) {
            fva_rows.push(FrogFvaSingle {
                model: model_id.to_string(),
                objective: obj.id.clone(),
                reaction: row.reaction,
                flux: row.flux,
                status: status_code(&row.status),
                minimum: row.minimum,
                maximum: row.maximum,
                fraction_optimum: fraction_of_optimum,
            });
        }
        for row in reaction_deletion_with(model, o, &all_reactions, mode) {
            reaction_rows.push(FrogReactionDeletion {
                model: model_id.to_string(),
                objective: obj.id.clone(),
                reaction: row.id,
                status: status_code(&row.status),
                value: row.value,
            });
        }
        for row in gene_deletion_with(model, o, &all_genes, mode) {
            gene_rows.push(FrogGeneDeletion {
                model: model_id.to_string(),
                objective: obj.id.clone(),
                gene: row.id,
                status: status_code(&row.status),
                value: row.value,
            });
        }
    }

    FrogTables {
        objective,
        fva: fva_rows,
        reaction_deletion: reaction_rows,
        gene_deletion: gene_rows,
    }
}
