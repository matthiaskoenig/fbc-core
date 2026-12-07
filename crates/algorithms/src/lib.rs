//! The algorithms a FROG report needs.
//!
//! Each takes a model and an objective index, because the FROG specification asks for an entry
//! per objective of the model. None of them knows what solves the problem: that is
//! `fbc-core-lp`, whose [`Status`] and [`Basis`] they pass through.

mod fba;
mod fva;

pub use fba::{FbaResult, fba, fba_all};
pub use fbc_core_lp::{Basis, Status};
pub use fva::{FvaRow, fva, row_status};
