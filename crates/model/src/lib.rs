//! The flux balance constraints model of `fbc-core`.
//!
//! [`FbcModel`] is what a solver needs and nothing more: the reactions and species as
//! identifiers, the flux bounds already resolved to numbers, the objectives as reaction indices
//! and coefficients, the gene products, and the gene-protein-reaction association of each
//! reaction. It knows nothing about what solves it.
//!
//! Everything a reaction or a species is indexed by is its position in [`FbcModel::reactions`]
//! or [`FbcModel::species`], which is document order, so two reads of one document give
//! identical indices and a run is reproducible.

mod bounds;
mod gpr;
mod stoichiometry;

pub use gpr::active;
pub use stoichiometry::Stoichiometry;

use sbmlsim_sbml::{Gpr, Model, ObjectiveKind, VariableType};

/// A failure to build the model from a document.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The document could not be read at all.
    #[error("the document could not be read: {0}")]
    Read(#[from] sbmlsim_sbml::ReadError),
    /// The model declares no `fbc` package, so it has no flux balance problem.
    #[error("the model declares no fbc package, so it has no flux balance problem")]
    NoFbc,
    /// The model declares `fbc` but lists no objective.
    #[error("the model declares fbc but lists no objective to optimise")]
    NoObjective,
    /// `fbc:activeObjective` names an objective the model does not list.
    #[error("the active objective {0} is not one of the objectives of the model")]
    UnknownActiveObjective(String),
    /// A reaction carries no lower or upper flux bound, and the model is strict.
    #[error("reaction {reaction} carries no flux bound, which fbc:strict=\"true\" requires")]
    MissingBound {
        /// The reaction.
        reaction: String,
    },
    /// A flux bound names a parameter the model does not define.
    #[error(
        "the flux bound of reaction {reaction} names the parameter {parameter}, which the model does not define"
    )]
    UnknownBoundParameter {
        /// The reaction.
        reaction: String,
        /// The parameter it names.
        parameter: String,
    },
    /// A flux bound names a parameter which is not constant, so it is not a bound.
    #[error(
        "the flux bound of reaction {reaction} names the parameter {parameter}, which is not constant"
    )]
    NonConstantBoundParameter {
        /// The reaction.
        reaction: String,
        /// The parameter it names.
        parameter: String,
    },
    /// A flux bound names a parameter with no value, or with a value it cannot take.
    #[error(
        "the flux bound of reaction {reaction} names the parameter {parameter}, whose value cannot be that bound: a lower bound is a number or -INF, an upper bound a number or INF, and neither is NaN"
    )]
    NonFiniteBound {
        /// The reaction.
        reaction: String,
        /// The parameter it names.
        parameter: String,
    },
    /// A reaction's resolved bounds leave it nothing to do: the lower one is above the upper one.
    #[error(
        "reaction {reaction} has the lower flux bound {lower} above its upper flux bound {upper}, so no flux satisfies it"
    )]
    EmptyBoundRange {
        /// The reaction.
        reaction: String,
        /// Its resolved lower bound.
        lower: f64,
        /// Its resolved upper bound.
        upper: f64,
    },
    /// A reaction names a species the model does not declare.
    #[error("reaction {reaction} names the species {species}, which the model does not declare")]
    UnknownSpecies {
        /// The reaction.
        reaction: String,
        /// The species it names.
        species: String,
    },
    /// An objective names a reaction the model does not declare.
    #[error(
        "the objective {objective} names the reaction {reaction}, which the model does not declare"
    )]
    UnknownObjectiveReaction {
        /// The objective.
        objective: String,
        /// The reaction it names.
        reaction: String,
    },
    /// A flux objective is quadratic, and the flux analyses of the first step are linear.
    #[error(
        "the objective {objective} is quadratic, which the linear flux analyses cannot optimise"
    )]
    QuadraticObjective {
        /// The objective.
        objective: String,
    },
    /// The model carries the `<fbc:listOfFluxBounds>` of `fbc` Version 1, a bound as an element
    /// of the model rather than an attribute of its reaction, which the flux analyses do not
    /// read: solving it would leave every reaction without its bound.
    #[error(
        "the model carries {count} flux bounds of fbc version 1 (listOfFluxBounds), which the flux analyses do not read; convert the model to fbc version 2 or 3, where a bound is an attribute of its reaction"
    )]
    FluxBoundsOfVersion1 {
        /// The number of `<fbc:fluxBound>` elements.
        count: usize,
    },
    /// The model carries `fbc` Version 3 user-defined constraints, which are not applied.
    #[error(
        "the model carries fbc user-defined constraints, which the flux analyses do not yet apply"
    )]
    UserDefinedConstraints,
}

/// A gene product of the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneProduct {
    /// Its `fbc:id`, for instance `G_b0008`.
    pub id: String,
    /// Its `fbc:label`, for instance `b0008`.
    pub label: String,
}

/// An objective of the model, as reaction indices and coefficients.
#[derive(Debug, Clone, PartialEq)]
pub struct FbcObjective {
    /// Its `fbc:id`.
    pub id: String,
    /// Whether it is maximised; `false` means minimised.
    pub maximize: bool,
    /// Its terms, as `(reaction index, coefficient)`.
    pub terms: Vec<(usize, f64)>,
}

/// The flux balance constraints model.
#[derive(Debug, Clone)]
pub struct FbcModel {
    /// The reactions, in document order. Every reaction index is a position here.
    pub reactions: Vec<String>,
    /// The species that carry a steady-state row, in document order: every species whose
    /// `boundaryCondition` is false. A boundary species is held by its environment, not by the
    /// steady state, so it is not a row of the problem at all.
    pub species: Vec<String>,
    /// The resolved lower flux bound of each reaction, indexed like [`Self::reactions`].
    pub lower: Vec<f64>,
    /// The resolved upper flux bound of each reaction, indexed like [`Self::reactions`].
    pub upper: Vec<f64>,
    /// The objectives, in document order.
    pub objectives: Vec<FbcObjective>,
    /// The index into [`Self::objectives`] of the one `fbc:activeObjective` names.
    pub active_objective: usize,
    /// The gene products, in document order.
    pub gene_products: Vec<GeneProduct>,
    /// The gene-protein-reaction association of each reaction, indexed like
    /// [`Self::reactions`]. `None` means the reaction carries none, which is not the same as
    /// an association that is false: a reaction with no association is never knocked out.
    pub associations: Vec<Option<Gpr>>,
    /// Whether the model declares `fbc:strict="true"`.
    pub strict: bool,
    /// The stoichiometry: a column per reaction, a row per species of [`Self::species`].
    pub stoichiometry: Stoichiometry,
}

impl FbcModel {
    /// Builds the model from a document the reader has already read.
    pub fn from_sbml(model: &Model) -> Result<FbcModel, ModelError> {
        let fbc = model.fbc.as_ref().ok_or(ModelError::NoFbc)?;
        if !fbc.flux_bounds.is_empty() {
            return Err(ModelError::FluxBoundsOfVersion1 {
                count: fbc.flux_bounds.len(),
            });
        }
        if fbc.has_user_defined_constraints {
            return Err(ModelError::UserDefinedConstraints);
        }
        if fbc.objectives.is_empty() {
            return Err(ModelError::NoObjective);
        }

        let reactions: Vec<String> = model.reactions.iter().map(|r| r.id.clone()).collect();
        let species: Vec<String> = model
            .species
            .iter()
            .filter(|s| !s.boundary_condition)
            .map(|s| s.id.clone())
            .collect();

        let stoichiometry = Stoichiometry::build(model, &species)?;
        let (lower, upper) = bounds::resolve(model, fbc.strict)?;

        let index = |id: &str| reactions.iter().position(|r| r == id);
        let mut objectives = Vec::with_capacity(fbc.objectives.len());
        for o in &fbc.objectives {
            let mut terms = Vec::with_capacity(o.flux_objectives.len());
            for f in &o.flux_objectives {
                if f.variable_type == VariableType::Quadratic {
                    return Err(ModelError::QuadraticObjective {
                        objective: o.id.clone(),
                    });
                }
                let r = index(&f.reaction).ok_or_else(|| ModelError::UnknownObjectiveReaction {
                    objective: o.id.clone(),
                    reaction: f.reaction.clone(),
                })?;
                terms.push((r, f.coefficient));
            }
            objectives.push(FbcObjective {
                id: o.id.clone(),
                maximize: o.kind == ObjectiveKind::Maximize,
                terms,
            });
        }

        let active = fbc
            .active_objective
            .as_deref()
            .ok_or(ModelError::NoObjective)?;
        let active_objective = objectives
            .iter()
            .position(|o| o.id == active)
            .ok_or_else(|| ModelError::UnknownActiveObjective(active.to_string()))?;

        Ok(FbcModel {
            reactions,
            species,
            lower,
            upper,
            objectives,
            active_objective,
            gene_products: fbc
                .gene_products
                .iter()
                .map(|g| GeneProduct {
                    id: g.id.clone(),
                    label: g.label.clone(),
                })
                .collect(),
            associations: model
                .reactions
                .iter()
                .map(|r| r.gene_product_association.clone())
                .collect(),
            strict: fbc.strict,
            stoichiometry,
        })
    }

    /// The index of a reaction by its identifier.
    pub fn reaction_index(&self, id: &str) -> Option<usize> {
        self.reactions.iter().position(|r| r == id)
    }
}
