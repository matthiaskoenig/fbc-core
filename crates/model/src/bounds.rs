//! Flux bound resolution.
//!
//! A reaction does not carry its bounds as numbers: `fbc:lowerFluxBound` and
//! `fbc:upperFluxBound` name parameters, and resolving a bound means looking the parameter up
//! and insisting it is a constant with a finite value. The reader deliberately leaves this to
//! whoever solves the problem, because what the identifiers mean is the consumer's decision.

use crate::ModelError;
use sbmlsim_sbml::Model;

/// The resolved `(lower, upper)` bound of every reaction, indexed in document order.
pub(crate) fn resolve(model: &Model, strict: bool) -> Result<(Vec<f64>, Vec<f64>), ModelError> {
    let mut lower = Vec::with_capacity(model.reactions.len());
    let mut upper = Vec::with_capacity(model.reactions.len());
    for r in &model.reactions {
        let lo = bound(
            model,
            &r.id,
            r.lower_flux_bound.as_deref(),
            strict,
            f64::NEG_INFINITY,
        )?;
        let hi = bound(
            model,
            &r.id,
            r.upper_flux_bound.as_deref(),
            strict,
            f64::INFINITY,
        )?;
        if lo > hi {
            return Err(ModelError::EmptyBoundRange {
                reaction: r.id.clone(),
                lower: lo,
                upper: hi,
            });
        }
        lower.push(lo);
        upper.push(hi);
    }
    Ok((lower, upper))
}

/// One bound: the value of the parameter it names, or `absent` when it names none and the model
/// is not strict.
///
/// `absent` is both the value an unnamed bound takes and the only infinity this bound may hold.
/// That is not a coincidence: the strict restrictions of fbc V2 say a `lowerFluxBound` may not
/// point to a parameter whose value is `INF`, and an `upperFluxBound` may not point to one whose
/// value is `-INF`, which leaves each direction exactly the infinity that leaves it unbounded -
/// the same thing an absent bound means. `NaN` is never a bound, and neither is a parameter with
/// no value at all, because the specification requires the value attribute to be set.
fn bound(
    model: &Model,
    reaction: &str,
    named: Option<&str>,
    strict: bool,
    absent: f64,
) -> Result<f64, ModelError> {
    let Some(id) = named else {
        return if strict {
            Err(ModelError::MissingBound {
                reaction: reaction.to_string(),
            })
        } else {
            Ok(absent)
        };
    };
    let p = model
        .parameters
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ModelError::UnknownBoundParameter {
            reaction: reaction.to_string(),
            parameter: id.to_string(),
        })?;
    if !p.constant {
        return Err(ModelError::NonConstantBoundParameter {
            reaction: reaction.to_string(),
            parameter: id.to_string(),
        });
    }
    match p.value {
        Some(v) if v.is_finite() || v == absent => Ok(v),
        _ => Err(ModelError::NonFiniteBound {
            reaction: reaction.to_string(),
            parameter: id.to_string(),
        }),
    }
}
