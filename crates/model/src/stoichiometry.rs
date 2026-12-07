//! The stoichiometric matrix in compressed sparse column form.
//!
//! One column per reaction, one row per species that carries a steady-state constraint. A
//! boundary species is held by its environment rather than by the steady state, so it carries
//! no row and a reference to it contributes nothing; a reference to a species the model never
//! declares is a different thing entirely and is refused.

use crate::ModelError;
use sbmlsim_sbml::Model;
use std::collections::BTreeMap;

/// The stoichiometry, compressed by column.
#[derive(Debug, Clone, Default)]
pub struct Stoichiometry {
    /// Where each column starts in [`Self::rows`] and [`Self::values`], of length
    /// `reactions + 1`, so column `j` is the range `columns[j]..columns[j + 1]`.
    pub columns: Vec<usize>,
    /// The row of each entry, ascending within a column.
    pub rows: Vec<usize>,
    /// The coefficient of each entry, never zero.
    pub values: Vec<f64>,
    /// How many rows the matrix has, which is how many species carry a constraint.
    pub n_rows: usize,
}

impl Stoichiometry {
    /// The entries of one reaction's column, as `(row, coefficient)`, ascending by row.
    pub fn column(&self, reaction: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let range = self.columns[reaction]..self.columns[reaction + 1];
        range.map(move |k| (self.rows[k], self.values[k]))
    }

    /// Builds the matrix. `species` is the rows, in order; a species of the model which is not
    /// in it is a boundary species and contributes nothing.
    pub(crate) fn build(model: &Model, species: &[String]) -> Result<Stoichiometry, ModelError> {
        let row: BTreeMap<&str, usize> = species
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i))
            .collect();
        let declared: BTreeMap<&str, ()> =
            model.species.iter().map(|s| (s.id.as_str(), ())).collect();

        let mut columns = Vec::with_capacity(model.reactions.len() + 1);
        let mut rows = Vec::new();
        let mut values = Vec::new();
        columns.push(0);
        for r in &model.reactions {
            // a BTreeMap both sums a species named twice and keeps the column sorted by row
            let mut column: BTreeMap<usize, f64> = BTreeMap::new();
            for (refs, sign) in [(&r.reactants, -1.0), (&r.products, 1.0)] {
                for sr in refs {
                    if !declared.contains_key(sr.species.as_str()) {
                        return Err(ModelError::UnknownSpecies {
                            reaction: r.id.clone(),
                            species: sr.species.clone(),
                        });
                    }
                    let Some(&i) = row.get(sr.species.as_str()) else {
                        continue; // declared, but a boundary species: no row to contribute to
                    };
                    *column.entry(i).or_insert(0.0) += sign * sr.stoichiometry.unwrap_or(1.0);
                }
            }
            for (i, v) in column {
                if v != 0.0 {
                    rows.push(i);
                    values.push(v);
                }
            }
            columns.push(rows.len());
        }
        Ok(Stoichiometry {
            columns,
            rows,
            values,
            n_rows: species.len(),
        })
    }
}
