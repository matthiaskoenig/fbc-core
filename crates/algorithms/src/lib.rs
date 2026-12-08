//! The algorithms a FROG report needs.
//!
//! Each takes a model and an objective index, because the FROG specification asks for an entry
//! per objective of the model. None of them knows what solves the problem: that is
//! `fbc-core-lp`, whose [`Status`] and [`Basis`] they pass through.

mod deletion;
mod fba;
mod fva;
pub mod parallel;

pub use deletion::{
    DeletionRow, gene_deletion, gene_deletion_with, reaction_deletion, reaction_deletion_with,
};
pub use fba::{FbaResult, fba, fba_all, fba_all_with, fba_with};
pub use fbc_core_lp::{Basis, Mode, Status};
pub use fva::{FvaRow, HELD_SLACK, fraction_of_optimum, fva, fva_with, held_bounds, row_status};
