//! The flux balance linear program, over [`feasible`].
//!
//! This crate is the only place `feasible` is named. Everything above it works in reaction
//! indices and sees [`Status`], [`Solved`] and an opaque [`Basis`], so a second solver could be
//! put behind this interface without touching an algorithm.
//!
//! The settings are pinned for reproducibility rather than speed: one method, one thread, no
//! concurrent racing, and the same settings on `wasm32` as natively, so the browser and the
//! command line agree. `feasible` 0.4 has no `Method::Dual`; `Method::Auto` is the dual simplex
//! once a start basis is given, which is every solve after the first.

use fbc_core_model::FbcModel;
use feasible::{Constr, Method, Model as FeasibleModel, Options, Outcome, Sense, Var};

pub use feasible::Basis;

mod exact;

/// Which arithmetic a solve uses.
///
/// `Float` is the default and is what every FROG report is compared against; `Exact` solves the
/// same program in rational arithmetic, which is slower and reproducible to the bit. The
/// `exact` module of this crate documents what the choice does and does not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Floating point. The default.
    #[default]
    Float,
    /// Exact rational arithmetic.
    Exact,
}

/// What a solve is asked to report, beyond its status and its optimum.
///
/// The solver hands back the whole flux vector and the basis by reference, and turning either
/// into something a caller can keep costs an allocation and a copy. A FROG report is mostly
/// solves that need neither: every row of the flux variability table and of both deletion
/// tables uses only the optimum, and a report of `iJR904` is about four thousand such solves.
/// Copying a thousand fluxes into each of them, and cloning a basis for each of them, is tens
/// of megabytes of work whose result is dropped on the next line.
///
/// So a caller says what it needs. The default is the optimum and nothing else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Want {
    /// The flux of every reaction.
    pub fluxes: bool,
    /// The basis, to warm start a later solve from.
    pub basis: bool,
}

impl Want {
    /// The optimum and the status, and nothing else. The default.
    pub const OPTIMUM: Want = Want {
        fluxes: false,
        basis: false,
    };
    /// The basis as well, for the solve that a loop of solves starts from.
    pub const BASIS: Want = Want {
        fluxes: false,
        basis: true,
    };
    /// Everything the solver knows.
    pub const EVERYTHING: Want = Want {
        fluxes: true,
        basis: true,
    };
}

/// What came of a solve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// An optimal solution was found.
    Optimal,
    /// The problem has no feasible point.
    Infeasible,
    /// The objective can be improved without bound.
    Unbounded,
    /// Something else: a limit, or numerical trouble. The string is what the solver said.
    Other(String),
}

/// A solved problem.
#[derive(Debug, Clone)]
pub struct Solved {
    /// What came of it.
    pub status: Status,
    /// The optimal objective value, or `None` when there is not one.
    pub objective: Option<f64>,
    /// The optimum as an exact `"numerator/denominator"` fraction, in [`Mode::Exact`] only.
    pub exact_objective: Option<String>,
    /// The flux of every reaction, indexed like `FbcModel::reactions`; empty when not optimal.
    pub fluxes: Vec<f64>,
    /// The basis of the optimum, to start the next solve from.
    pub basis: Option<Basis>,
}

impl Solved {
    /// The answer when there is no optimum: a status and nothing else.
    fn not_optimal(status: Status) -> Solved {
        Solved {
            status,
            objective: None,
            exact_objective: None,
            fluxes: Vec::new(),
            basis: None,
        }
    }
}

/// The flux balance linear program of a model.
///
/// `Clone` is what makes a parallel loop possible: setting an objective or a bound takes
/// `&mut self`, so two solves cannot share one program, but each worker can own a copy of a
/// program that is already built and already holds its objective row. Cloning is per worker,
/// not per solve.
#[derive(Clone)]
pub struct Lp {
    lp: FeasibleModel,
    vars: Vec<Var>,
    /// The row that holds the objective for flux variability. It exists from the start, relaxed
    /// to the whole line, because `feasible` 0.4 cannot remove a constraint.
    held: Constr,
    /// Which variables carry a coefficient in the held row, so they can be cleared.
    held_terms: Vec<Var>,
    /// Which variables carry an objective coefficient, so they can be cleared.
    objective_terms: Vec<Var>,
}

/// The settings every solve uses. See the module documentation for why they are these.
///
/// `presolve` is the one setting that depends on the solve rather than being fixed, and it is
/// the difference between a report of a genome scale model taking minutes and taking twenty
/// of them. Presolve simplifies the problem before the simplex sees it, which earns its cost
/// on a problem the solver has not met. In a FROG report the solver meets the same matrix four
/// thousand times with one objective coefficient or one bound changed, and pays for presolving
/// all 1075 columns of `iJR904` again every time: it was 92% of the cost of a warm solve, 610 ms
/// of 664.
///
/// So a solve that starts from a basis - which is every solve in a loop - does not presolve, and
/// a cold solve does. The cost is accuracy in the last bits, and the division is drawn where
/// that matters: measured against the exact optimum of `e_coli_core`, presolving puts the
/// optimum 0.88 units in the last place from the truth and not presolving puts it 4.12. The
/// objective table's value is the number every comparison of two FROG reports starts from and
/// is held bit for bit between builds, so it comes from a cold solve and still presolves. The
/// flux variability bounds and the deletion values come from the loops, and are compared at
/// 1e-6 - eight orders of magnitude away from four units in the last place.
fn options(warm: Option<&Basis>) -> Options {
    let base = Options::default()
        .method(Method::Auto)
        .threads(1)
        .concurrent(false)
        .presolve(warm.is_none());
    match warm {
        Some(b) => base.warm_start(b.clone()),
        None => base,
    }
}

impl Lp {
    /// Builds the program: a variable per reaction, bounded as the model resolved it, and a row
    /// per species asserting the steady state. No objective is set.
    pub fn new(model: &FbcModel) -> Lp {
        let mut lp = FeasibleModel::new(Sense::Maximize);
        let vars: Vec<Var> = (0..model.reactions.len())
            .map(|i| lp.add_var((model.lower[i], model.upper[i]), 0.0))
            .collect();

        // S v = 0, built by row: the matrix is compressed by column, so collect first
        let mut rows: Vec<feasible::LinExpr> = (0..model.stoichiometry.n_rows)
            .map(|_| feasible::LinExpr::new())
            .collect();
        for (j, &v) in vars.iter().enumerate() {
            for (i, s) in model.stoichiometry.column(j) {
                rows[i].add_term(v, s);
            }
        }
        for expr in rows {
            lp.add_constr(expr, 0.0);
        }

        let held = lp.add_constr(feasible::LinExpr::new(), (f64::NEG_INFINITY, f64::INFINITY));
        Lp {
            lp,
            vars,
            held,
            held_terms: Vec::new(),
            objective_terms: Vec::new(),
        }
    }

    /// Sets the objective, clearing whatever was there.
    pub fn set_objective(&mut self, terms: &[(usize, f64)], maximize: bool) {
        for v in self.objective_terms.drain(..) {
            self.lp.set_obj(v, 0.0);
        }
        for &(i, c) in terms {
            let v = self.vars[i];
            self.lp.set_obj(v, c);
            self.objective_terms.push(v);
        }
        self.lp.set_sense(if maximize {
            Sense::Maximize
        } else {
            Sense::Minimize
        });
    }

    /// Sets one reaction's bounds.
    pub fn set_bounds(&mut self, reaction: usize, bounds: (f64, f64)) {
        self.lp.set_bounds(self.vars[reaction], bounds);
    }

    /// Holds a linear combination of fluxes between `bounds`.
    ///
    /// This is the extra row flux variability needs to pin the objective at a fraction of its
    /// optimum. Call it with `(f64::NEG_INFINITY, f64::INFINITY)` to release the row, which is
    /// how a constraint is retired in `feasible` 0.4: there is no way to remove one.
    pub fn hold_objective(&mut self, terms: &[(usize, f64)], bounds: (f64, f64)) {
        for v in self.held_terms.drain(..) {
            self.lp.set_coef(self.held, v, 0.0);
        }
        for &(i, c) in terms {
            let v = self.vars[i];
            self.lp.set_coef(self.held, v, c);
            self.held_terms.push(v);
        }
        self.lp.set_constr_bounds(self.held, bounds);
    }

    /// Solves, optionally starting from a basis, and reports everything.
    ///
    /// This is [`Lp::solve_with`] with [`Mode::Float`] and [`Want::EVERYTHING`]. A solve in a
    /// loop should ask for less; see [`Want`].
    pub fn solve(&self, warm: Option<&Basis>) -> Solved {
        self.solve_with(Mode::Float, warm, Want::EVERYTHING)
    }

    /// Solves in the given arithmetic, reporting what `want` asks for.
    pub fn solve_with(&self, mode: Mode, warm: Option<&Basis>, want: Want) -> Solved {
        match mode {
            Mode::Float => self.solve_float(warm, want),
            Mode::Exact => self.solve_exact(warm, want),
        }
    }

    fn solve_float(&self, warm: Option<&Basis>, want: Want) -> Solved {
        let opts = options(warm);
        match self.lp.solve(&opts) {
            Ok(Outcome::Optimal(s)) => Solved {
                status: Status::Optimal,
                objective: Some(s.objective()),
                exact_objective: None,
                fluxes: if want.fluxes {
                    s.values().to_vec()
                } else {
                    Vec::new()
                },
                basis: if want.basis { s.basis().cloned() } else { None },
            },
            Ok(Outcome::Infeasible) => Solved::not_optimal(Status::Infeasible),
            Ok(Outcome::Unbounded) => Solved::not_optimal(Status::Unbounded),
            Ok(Outcome::Stopped { limit, .. }) => {
                Solved::not_optimal(Status::Other(format!("{limit:?}")))
            }
            Err(e) => Solved::not_optimal(Status::Other(e.to_string())),
        }
    }

    /// A Farkas certificate of infeasibility, as the row multipliers in decimal.
    ///
    /// This is a second, exact solve in rational arithmetic: the ordinary [`Self::solve`]
    /// reports infeasibility without proving it. `None` means the exact solve did not find the
    /// problem infeasible, which includes an optimal one.
    pub fn certify_infeasible(&self) -> Option<Vec<String>> {
        match self.lp.solve_exact(&options(None)) {
            Ok(feasible::ExactOutcome::Infeasible(c)) => {
                Some(c.farkas().iter().map(|r| r.to_string()).collect())
            }
            _ => None,
        }
    }
}
