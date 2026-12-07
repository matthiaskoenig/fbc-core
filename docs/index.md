# fbc-core

A Rust engine for the SBML Level 3 package `fbc` (flux balance constraints) and the four
algorithms a [FROG](https://www.ebi.ac.uk/biomodels/curation/frog) report is made of: flux
balance analysis, flux variability analysis, single reaction deletion and single gene deletion.

It exists to be an **independent witness** of FROG curation. A FROG report is evidence only if
its two sets of numbers were produced independently, so two properties come before speed.

## It runs in the browser

Everything in the core path builds for `wasm32-unknown-unknown`, with no C or C++ dependency
anywhere. The module is 3.06 MB, 977 kB gzipped, and declares no imports at all: it cannot reach
a network, a file or a clock, because there is nothing for it to call.

A witness that needs a backend is not available to the person checking a model. The
[live demo](in-the-browser.md) curates `e_coli_core` with nothing behind it.

## It is reproducible

One algorithm, one thread, no concurrent racing of methods, the same solver settings in
`wasm32` as natively, and a test that runs a model ten times and asserts the output is
identical. Two native runs are byte for byte the same, and so are two runs in a page.

There is deliberately **no flag that changes the solver's settings**. A caller who could change
them could make a report that does not reproduce, which is the whole point. See
[Reproducibility](reproducibility.md) for how far the browser and the command line agree, and
for the exact rational mode.

## Where the parts come from

Parsing is not here: SBML is read by
[sbmlsim-sbml](https://crates.io/crates/sbmlsim-sbml), and the linear programs are solved by
[feasible](https://crates.io/crates/feasible), a pure-Rust solver.

| Crate | What it does |
|---|---|
| `fbc-core-model` | the model: identifiers, stoichiometry, resolved flux bounds, gene associations |
| `fbc-core-lp` | the flux balance linear program, the only place `feasible` is named |
| `fbc-core-algorithms` | flux balance analysis, flux variability, reaction and gene deletion |
| `fbc-core-frog` | the four FROG tables as plain data |
| `fbc-core-abi` | the JSON contract all three bindings are built on |

All three bindings go through one JSON contract, so they cannot disagree about what an answer
looks like. Nothing a caller can write makes the engine panic: a panic is an abort in a Python
extension and a trap in a wasm module, so every failure is an answer instead.

## Who uses it

[fbc_curation](https://github.com/matthiaskoenig/fbc_curation) depends on it as its second FROG
backend, beside cobrapy. The two share no code and no solver, which is what makes the comparison
between them worth making.
