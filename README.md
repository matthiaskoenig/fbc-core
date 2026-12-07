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
| `fbc-core-lp` | the flux balance linear program, the only place `feasible` is named |
| `fbc-core-algorithms` | flux balance analysis, flux variability, reaction and gene deletion |
| `fbc-core-frog` | the four FROG tables as plain data |

## The light benchmark

Every algorithm, in milliseconds, so it belongs in the edit-and-check loop rather than in an
occasional session. `e_coli_core`, 95 reactions and 137 gene products: the flux balance analysis
over every objective, flux variability over the first ten reactions by sorted identifier,
deletion of those same ten, and deletion of the first eight gene products plus `G_b2276` and
`G_b0008`. Run it with `cargo bench -p fbc-core-bench`.

| | fbc-core | cobrapy with GLPK, warm | cobrapy with GLPK, cold |
|---|---|---|---|
| flux balance analysis | 0.75 ms | 0.45 ms | 1.0 ms |
| flux variability, 10 reactions | 4.43 ms | 2.84 ms | 51.8 ms |
| reaction deletion, 10 | 1.83 ms | 1.61 ms | 1.8 ms |
| gene deletion, 9 | 1.80 ms | 1.52 ms | 1.6 ms |
| **the whole subset** | **8.97 ms** | **6.51 ms** | **56.1 ms** |

cobrapy 0.29.1 with GLPK, `processes=1`, on the same machine on 2026-12-07; warm is the best of
five calls and cold is the first, the difference being state cobrapy builds and then keeps.

**The subset is 1.38x cobrapy warm, and the reason is known.** Each algorithm is a standalone
call that establishes its own starting basis, so the wild-type solve is paid four times over the
subset rather than once; at 0.75 ms each that is about 2.25 ms of the 8.97. Building the linear
program is not the cost - that is 14 µs. Sharing one warm program across a run needs an
interface the callers of it will define, so it waits for them.

### The exact rational mode

`Mode::Exact` solves the same program in exact rational arithmetic instead of floating point.
It is an alternative mode a caller asks for, never the default, because the float mode is what
FROG reports today and what the comparison against cobrapy is against. What it buys is that
every number is the correctly rounded value of the true optimum rather than the endpoint of a
float simplex, so two platforms cannot disagree about it - the reproducibility that issue #110
of `fbc_curation` went looking for.

**It costs 1.58x the float mode**, not the orders of magnitude rational arithmetic usually
implies: 977 µs against 620 µs for the flux balance analysis, measured in one run so the ratio
is comparable. `feasible` solves in floating point and then repairs and certifies the result in
rationals, so the exact mode pays for the certification, not for a rational simplex. The whole
four-table FROG report of `e_coli_core` is exact in about 2.5 seconds.

Every algorithm has an exact twin - `fba_with`, `fva_with`, `reaction_deletion_with`,
`gene_deletion_with`, `tables_with` - and the tables keep exactly the shape the float mode
gives them, because their field names and types are what `frog.py` fixes. The rational itself
is reported in one added field, `FbaResult::exact_value`, as a `"numerator/denominator"`
string.

## License

MIT.
