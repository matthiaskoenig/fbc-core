//! The exact rational solve.
//!
//! [`Mode::Exact`] solves the same program in exact rational arithmetic instead of floating
//! point. The numbers it reports have the same type and the same meaning as the float mode's:
//! what changes is that they are the correctly rounded value of the optimum the solver reached
//! rather than the endpoint of a float simplex. That is the reproducibility a FROG report
//! wants, and it is why this is a mode a caller chooses rather than a different set of numbers.
//!
//! It does not follow, and is not true, that two *builds* then agree bit for bit: the module
//! built for `wasm32-unknown-unknown` and the native binary differ on a handful of flux
//! variability bounds by one or two units in the last place, in this mode more than in the
//! float one. `js/test/parity.test.mjs` measures that and holds it to 1e-12 relative; README.md
//! records what is known about it, which is not yet why.
//!
//! The rational itself is reported in one place, [`Solved::exact_objective`], because JSON has
//! no rational type and the FROG tables have the field names and types `frog.py` fixes.

use feasible::exact::ExactOutcome;
use num_rational::BigRational;

use crate::{Lp, Mode, Solved, Status, Want, options};

/// Renders a rational as `"numerator/denominator"`, which is exact and parses anywhere.
fn fraction(r: &BigRational) -> String {
    format!("{}/{}", r.numer(), r.denom())
}

impl Lp {
    /// Solves in exact rational arithmetic.
    ///
    /// `Unbounded` carries a certificate here where the float path has nothing attached; it is
    /// not surfaced yet, because no caller of this crate asks for it.
    pub(crate) fn solve_exact(&self, warm: Option<&crate::Basis>, want: Want) -> Solved {
        let opts = options(warm);
        match self.lp.solve_exact(&opts) {
            Ok(ExactOutcome::Optimal(s)) => Solved {
                status: Status::Optimal,
                objective: Some(s.objective_f64()),
                exact_objective: Some(fraction(s.objective())),
                // every flux is a rational here, so not asking for them saves the conversion
                // as well as the allocation
                fluxes: if want.fluxes {
                    s.values_f64()
                } else {
                    Vec::new()
                },
                // `feasible` 0.4 reports no basis from an exact solve, so an exact loop cannot
                // warm start at all: see the crate documentation
                basis: None,
            },
            Ok(ExactOutcome::Infeasible(_)) => Solved::not_optimal(Status::Infeasible),
            Ok(ExactOutcome::Unbounded(_)) => Solved::not_optimal(Status::Unbounded),
            Ok(ExactOutcome::Stopped(limit)) => {
                Solved::not_optimal(Status::Other(format!("{limit:?}")))
            }
            Err(e) => Solved::not_optimal(Status::Other(e.to_string())),
        }
    }
}

impl Mode {
    /// The name a caller writes, and the one an error message uses.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Float => "float",
            Mode::Exact => "exact",
        }
    }
}
