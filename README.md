# fbc-core

A Rust engine for the SBML Level 3 package `fbc` (flux balance constraints) and the algorithms
a [FROG](https://www.ebi.ac.uk/biomodels/curation/frog) report needs: flux balance analysis,
flux variability analysis, single reaction deletion and single gene deletion.

It exists to be an independent witness of FROG curation, so two properties come before speed:

- **It runs in the browser.** Everything in the core path builds for `wasm32-unknown-unknown`,
  with no C or C++ dependency anywhere, and the `wasm32` build gives the same numbers as the
  native one. A witness that needs a backend is not available to the person checking a model.
- **It is reproducible.** One algorithm, one thread, no concurrent racing of methods, the same
  settings on `wasm32` as natively, and a test that runs a model ten times and asserts the
  output is identical. A witness which gives a different answer on the second run is not a
  witness.

Parsing is not here: SBML is read by [sbmlsim-sbml](https://crates.io/crates/sbmlsim-sbml), and
the linear programs are solved by [feasible](https://crates.io/crates/feasible), a pure-Rust
solver.

## Crates

| Crate | What it does |
|---|---|
| `fbc-core-model` | the model: identifiers, stoichiometry, resolved flux bounds, gene associations |

## License

MIT.
