# fbc-core

[![ci](https://github.com/matthiaskoenig/fbc-core/actions/workflows/ci.yml/badge.svg)](https://github.com/matthiaskoenig/fbc-core/actions/workflows/ci.yml)
[![docs](https://github.com/matthiaskoenig/fbc-core/actions/workflows/docs.yml/badge.svg)](https://matthiaskoenig.github.io/fbc-core/)
[![PyPI](https://img.shields.io/pypi/v/fbc-core.svg?logo=pypi&logoColor=white&label=PyPI)](https://pypi.org/project/fbc_core/)
[![npm](https://img.shields.io/npm/v/fbc-core.svg?logo=npm&logoColor=white&label=npm)](https://www.npmjs.com/package/fbc-core)
[![python](https://img.shields.io/pypi/pyversions/fbc-core.svg?logo=python&logoColor=white&label=python)](https://pypi.org/project/fbc_core/)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A Rust engine for the SBML Level 3 package `fbc` (flux balance constraints) and the algorithms
a [FROG](https://www.ebi.ac.uk/biomodels/curation/frog) report needs: flux balance analysis,
flux variability analysis, single reaction deletion and single gene deletion.

It exists to be an independent witness of FROG curation, so two properties come before speed:

- **It runs in the browser.** Everything in the core path builds for `wasm32-unknown-unknown`,
  with no C or C++ dependency anywhere, and the module a page loads gives the same numbers as
  the native build to within a unit in the last place, which `js/test/parity.test.mjs` checks
  report against report. A witness that needs a backend is not available to the person checking
  a model. See [how far the two agree](#how-far-the-browser-and-the-command-line-agree).
- **It is reproducible.** One algorithm, one thread, no concurrent racing of methods, the same
  settings on `wasm32` as natively, and a test that runs a model ten times and asserts the
  output is identical. Each platform repeats itself exactly: two native runs are byte for byte
  the same, and so are two runs in a page. A witness which gives a different answer on the
  second run is not a witness.

Parsing is not here: SBML is read by [sbmlsim-sbml](https://crates.io/crates/sbmlsim-sbml), and
the linear programs are solved by [feasible](https://crates.io/crates/feasible), a pure-Rust
solver.

Documentation: https://matthiaskoenig.github.io/fbc-core/, with drawings of how the crates fit
together and of what a FROG report holds.

## Crates

| Crate | What it does |
|---|---|
| `fbc-core` | the one dependency a Rust program needs: `frog`, `archive`, and everything below |
| `fbc-core-model` | the model: identifiers, stoichiometry, resolved flux bounds, gene associations |
| `fbc-core-lp` | the flux balance linear program, the only place `feasible` is named |
| `fbc-core-algorithms` | flux balance analysis, flux variability, reaction and gene deletion |
| `fbc-core-frog` | the four FROG tables as plain data, and the files of a report |
| `fbc-core-omex` | FROG reports in and out of a COMBINE archive |
| `fbc-core-abi` | the JSON contract the command line, Python and JavaScript are built on |

## A FROG analysis

The same two steps in every language: the four tables of a FROG report, then the whole report -
the tables and the record of what produced them, which names fbc-core and its solver with their
versions - as a COMBINE archive. The Rust and the JavaScript examples are whole programs in the
repository, which CI runs on every commit.

### Rust

[`crates/core/examples/frog.rs`](crates/core/examples/frog.rs). The crates are not on crates.io
yet, so a project depends on the repository:

```toml
[dependencies]
fbc-core = { git = "https://github.com/matthiaskoenig/fbc-core" }
```

```rust
let text = std::fs::read_to_string("e_coli_core.xml")?;

let tables = fbc_core::frog(&text)?;
println!("{:?}", tables.objective[0].value);

let options = fbc_core::ReportOptions::default();
let archive = fbc_core::archive("e_coli_core.xml", &text, &tables, &options)?;
std::fs::write("e_coli_core.omex", archive)?;
```

```bash
cargo run --release -p fbc-core --example frog -- \
    crates/model/tests/data/e_coli_core.xml e_coli_core.omex
```

See [Rust](https://matthiaskoenig.github.io/fbc-core/rust/) for the rest of the crate.

### JavaScript

[`js/examples/frog.mjs`](js/examples/frog.mjs), in Node. In a browser the same calls run with
`fbc-core.mjs` and `fbc_core.wasm` served beside the page.

```bash
npm install fbc-core
```

```javascript
import { readFile, writeFile } from "node:fs/promises";
import { load } from "fbc-core";

const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
const modelText = await readFile("e_coli_core.xml", "utf8");

const tables = await core.frog(modelText);
console.log(tables.objective[0].value);

const archive = await core.archive(modelText, tables, { filename: "e_coli_core.xml" });
await writeFile("e_coli_core.omex", archive);
```

```bash
node js/examples/frog.mjs crates/model/tests/data/e_coli_core.xml e_coli_core.omex
```

See [JavaScript](https://matthiaskoenig.github.io/fbc-core/javascript/) for the other calls and a
page.

### Python

One abi3 wheel per platform, so one wheel serves every supported interpreter.

```bash
pip install fbc_core
```

```python
import fbc_core

model_text = open("e_coli_core.xml").read()

tables = fbc_core.frog(model_text)
print(tables["objective"][0]["value"])

archive = fbc_core.archive(model_text, tables, filename="e_coli_core.xml")
open("e_coli_core.omex", "wb").write(archive)
```

Every call takes the document as text and gives back plain lists and dictionaries. A refusal is
an `fbc_core.FbcCoreError` with the engine's own words in it, never a returned error code.

### The command line

One subcommand per algorithm, each writing JSON to standard output and exiting 0 for a result
and 1 for a refusal, whose reason goes to standard error as well. `archive` is both steps at
once.

```bash
cargo install --git https://github.com/matthiaskoenig/fbc-core fbc-core-cli
fbc-core archive e_coli_core.xml -o e_coli_core.omex
fbc-core frog e_coli_core.xml > e_coli_core.frog.json
fbc-core fva e_coli_core.xml --reaction R_ACALD --fraction 0.9
fbc-core fba e_coli_core.xml --exact
```

### What a report says produced it

Every binding says which engine and which solver it is, with their versions, which is what a
report's `metadata.json` records:

| | the engine | the solver |
|---|---|---|
| Rust | `fbc_core::VERSION` | `fbc_core::SOLVER`, `fbc_core::SOLVER_VERSION` |
| JavaScript | `core.about.version` | `core.about.solver`, `core.about.solverVersion` |
| Python | `fbc_core.__version__` | `fbc_core.SOLVER`, `fbc_core.SOLVER_VERSION` |
| command line | `fbc-core --version` | in every archive's `metadata.json` |

`feasible` is linked in rather than installed beside the engine, so its version cannot be looked
up at run time; the workspace pins it exactly, and a test holds the constant to the pin.

## The light benchmark

Every algorithm, in milliseconds, so it belongs in the edit-and-check loop rather than in an
occasional session. `e_coli_core`, 95 reactions and 137 gene products: the flux balance analysis
over every objective, flux variability over the first ten reactions by sorted identifier,
deletion of those same ten, and deletion of the first eight gene products plus `G_b2276` and
`G_b0008`. Run it with `cargo bench -p fbc-core-bench`.

| | fbc-core | cobrapy with GLPK, warm | cobrapy with GLPK, cold |
|---|---|---|---|
| flux balance analysis | 0.64 ms | 0.45 ms | 1.0 ms |
| flux variability, 10 reactions | 3.77 ms | 2.84 ms | 51.8 ms |
| reaction deletion, 10 | 2.44 ms | 1.61 ms | 1.8 ms |
| gene deletion, 9 | 1.49 ms | 1.52 ms | 1.6 ms |
| **the whole subset** | **9.21 ms** | **6.51 ms** | **56.1 ms** |

fbc-core on 2026-12-08; cobrapy 0.29.1 with GLPK, `processes=1`, on the same machine on
2026-12-07, where warm is the best of five calls and cold is the first, the difference being
state cobrapy builds and then keeps.

**The subset is 1.42x cobrapy warm, and both reasons are known.** The larger one is the
tolerance every solve works to: moving `FEASIBILITY_TOL` back to `feasible`'s own default and
changing nothing else takes the subset to 7.16 ms, so an order of magnitude of feasibility costs
2.05 ms of the 9.21. What it buys is a genome scale report that is correct and twenty-eight times
faster, which is the trade this project exists to make; `e_coli_core` pays for it without needing
it. The other reason is that each algorithm is a standalone call that establishes its own
starting basis, so the wild-type solve is paid four times over the subset rather than once; at
0.64 ms each that is about 2.5 ms. Building the linear program is not the cost - that is 11 µs.
Sharing one warm program across a run needs an interface the callers of it will define, so it
waits for them.

### A genome scale report

`iJR904`, which `crates/model/tests/data` holds: 761 species, 1075 reactions and 904 gene
products, so its four tables are 1075 flux variability rows over 2150 solves, 1075 reaction
deletions and 904 gene deletions. The whole report takes **4.6 seconds** on the twenty cores of
the machine above:

```
fbc-core frog crates/model/tests/data/iJR904.xml > iJR904.json
```

Every row is optimal with both bounds except one reaction deletion, `R_EX_glc__D_e`, which
removes the only carbon source and is infeasible. Compared table by table against a report of the
same model made by cobrapy 0.29.1 over HiGHS 1.16.1 - a different implementation of the simplex
method, reached through optlang's `hybrid` interface - using the comparison of `fbc_curation`,
nothing in the four tables differs by enough for the tolerances of the FROG specification to see.

Three of those 1075 flux variability rows report a maximum below their minimum, by 1.5e-9 at
worst. The two bounds are separate solves, each true to within the tolerance of the solver, so
near zero they can cross: HiGHS has the same fuzz on the same three rows, 7.2e-9 of it, and only
happens not to cross. The numbers are reported as the solver gives them rather than tidied.

### In the browser

`docs/demo/` is a page which loads the module, runs this same benchmark over `e_coli_core` and
shows the four tables. It is a test before it is a demonstration: `js/test/page.spec.mjs` drives
it in headless chromium from a static server with no cross-origin isolation, checks the growth
rate against cobrapy's, and asserts that **nothing is fetched once the page has loaded** and
that nothing at all is fetched from another origin. Build it and run it with

```bash
cargo build -p fbc-core-wasm --release --target wasm32-unknown-unknown
node js/build.mjs && cd js && npm install && npx playwright test
```

The module is 3.52 MB, 1.15 MB gzipped, and declares **no imports at all**: it cannot reach a
network, a file or a clock, because there is nothing for it to call.

| | native | wasmtime | Chromium | cobrapy with GLPK, warm |
|---|---|---|---|---|
| reading the document, and building the model from it | 4.15 ms | | 6.0 ms | |
| flux balance analysis | 0.75 ms | 1.02 ms | 1.5 ms | 0.45 ms |
| flux variability, 10 reactions | 4.43 ms | | 7.0 ms | 2.84 ms |
| reaction deletion, 10 | 1.83 ms | | 2.4 ms | 1.61 ms |
| gene deletion, 9 | 1.80 ms | | 2.3 ms | 1.52 ms |
| **the whole subset** | **8.97 ms** | **13.34 ms** | **13.2 ms** | **6.51 ms** |

Chromium 143, the best of five runs after one to warm the engine, the median of three sessions;
the browser column is net of reading the document, which every call pays because the contract is
text in and text out. The whole four-table FROG report of `e_coli_core` takes **102 ms** in the
page, reading the document included.

The first row is the one place the two columns are measured differently, so what each one is
belongs here rather than in a footnote. The native figure is the SBML read, 4.08 ms, plus
building the model from it, 75 µs; the browser figure is the cost of a whole call which fails
immediately after that work, which is the only way a page can see it from outside. The gap
between them is the round trip through the module's memory. Neither includes building the linear
program, which is 34 µs.

**The browser and wasmtime are the same speed here**, 13.2 ms against 13.34 ms, both about
1.47x native. The stage 0 spike reported 2.3x, and the difference is the native baseline rather
than the wasm: the spike shared one linear program across all four algorithms and took 6.27 ms
natively, where this engine builds one per algorithm and takes 8.97 ms. In absolute terms the
wasm time barely moved, 14.3 ms then against 13.3 ms now.

**Reading the document costs more than any single algorithm**, 4.08 ms against 0.75 ms for the
flux balance analysis itself. Every call hands the engine the document as text, so a caller
which runs four algorithms pays it four times. A FROG report is one call and pays it once, which
is the usage that matters; a caller which wants more than one analysis of one model would want a
handle to a model that was already read, and the contract has none.

### The exact rational mode

`Mode::Exact` solves the same program in exact rational arithmetic instead of floating point.
It is an alternative mode a caller asks for, never the default, because the float mode is what
FROG reports today and what the comparison against cobrapy is against. What it buys is that
every number is the correctly rounded value of the optimum the solver reached rather than the
endpoint of a float simplex - the reproducibility that issue #110 of `fbc_curation` went
looking for. It does not make two *builds* agree bit for bit, and measurably does not: see
below.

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

### How far the browser and the command line agree

The programme rests on the browser being the same witness as the command line, so this is
measured rather than asserted. `js/test/parity.test.mjs` runs a whole FROG report of
`e_coli_core` through the module a page loads and through the native binary and compares all 609
numbers of the four tables, in both modes.

- **The growth rate is bit for bit identical**, in both modes. That is the number every
  comparison of two FROG reports starts from, and the test allows it no difference at all.
- **The native build and `wasm32-wasip1` under wasmtime are bit for bit identical** across the
  whole report. This is what CI has always checked.
- **The native build and `wasm32-unknown-unknown` are not.** 89 of the 609 numbers differ in
  the float mode and 21 in the exact mode, each by one or two units in the last place: 2.2e-16
  relative at worst, a hundred million times inside the 1e-6 a FROG report is compared at. The
  exact mode's are all flux variability bounds; of the float mode's, 66 are deletion values. No
  curation verdict can turn on it.

**Why the two wasm builds differ is not yet known**, and that is an open question rather than a
settled one. The same `wasm32-wasip1` module gives identical output under wasmtime and under V8,
so the runtime is not the cause; the difference is between the two compilations. The test holds
the gap to 1e-12 relative, so if it ever widened into one that could change a verdict, CI would
say so.

## License

- Source code: [MIT](LICENSE)
- Documentation: [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)

The module, the wheel and the command line link third-party Rust crates, all under permissive
licenses: MIT, MIT OR Apache-2.0 (among them the solver `feasible`), and Zlib (`zlib-rs`, the
compression of the COMBINE archive). `sbmlsim-sbml` and `pymetadata-core` are MIT.

## Funding

Matthias König (MK) was supported by the Federal Ministry of Education and Research (BMBF,
Germany) within the research network Systems Medicine of the Liver (LiSyM, grant number
031L0054). MK is supported by the Federal Ministry of Education and Research (BMBF, Germany)
within ATLAS by grant number 031L0304B and by the German Research Foundation (DFG) within the
Research Unit Program FOR 5151 QuaLiPerF (Quantifying Liver Perfusion-Function Relationship in
Complex Resection - A Systems Medicine Approach) by grant number 436883643 and by grant number
465194077 (Priority Programme SPP 2311, Subproject SimLivA).

© 2026 Matthias König
