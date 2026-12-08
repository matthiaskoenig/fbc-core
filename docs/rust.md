# Rust

The engine is a set of library crates, and the bindings for Python, JavaScript and the command
line are thin layers over them. A Rust program uses the crates directly, with typed rows rather
than JSON.

## A FROG analysis

The four tables of a FROG report of one SBML model. This is
[`crates/frog/examples/frog.rs`](https://github.com/matthiaskoenig/fbc-core/blob/develop/crates/frog/examples/frog.rs),
which CI runs on every commit:

```rust
use fbc_core_frog::tables;
use fbc_core_model::FbcModel;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: frog <model.xml>")?;

    // sbmlsim-sbml reads the document, and fbc-core-model takes the fbc package out of it
    let text = std::fs::read_to_string(&path)?;
    let document = sbmlsim_sbml::read(&text)?;
    let model = FbcModel::from_sbml(&document.model)?;

    // every objective, at 100 % of the optimum in the flux variability table
    let model_id = document.model.id.clone().unwrap_or_default();
    let frog = tables(&model, &model_id, 1.0);

    for row in &frog.objective {
        match row.value {
            Some(value) => eprintln!("objective {}: optimal, {value}", row.objective),
            None => eprintln!("objective {}: infeasible", row.objective),
        }
    }
    eprintln!("{} flux variability rows", frog.fva.len());
    eprintln!("{} reaction deletions", frog.reaction_deletion.len());
    eprintln!("{} gene deletions", frog.gene_deletion.len());

    println!("{}", serde_json::to_string_pretty(&frog)?);
    Ok(())
}
```

Run it from a checkout of the repository:

```bash
cargo run --release -p fbc-core-frog --example frog -- \
    crates/model/tests/data/e_coli_core.xml > e_coli_core.frog.json
```

```text
objective obj: optimal, 0.8739215069684303
95 flux variability rows
95 reaction deletions
137 gene deletions
```

## In your own crate

The crates are not on crates.io yet, so a project depends on them from the repository:

```toml
[dependencies]
fbc-core-frog = { git = "https://github.com/matthiaskoenig/fbc-core" }
fbc-core-model = { git = "https://github.com/matthiaskoenig/fbc-core" }
sbmlsim-sbml = "0.73"
serde_json = "1"
```

With these four lines, the example above is a `src/main.rs` that builds and runs as it is. Add
`tag = "v0.1.5"` to each `git` dependency to pin a release rather than follow `develop`.

## What the crates offer

| Crate | What a caller takes from it |
|---|---|
| `fbc-core-model` | `FbcModel::from_sbml`, the model: identifiers, stoichiometry, resolved flux bounds, gene associations |
| `fbc-core-algorithms` | `fba_all`, `fva`, `reaction_deletion`, `gene_deletion`, one algorithm at a time, each returning the solver's own `Status` |
| `fbc-core-frog` | `tables`, the four FROG tables; `FrogReport`, the report's files (`metadata.json`, the four TSV files) and reading them back |
| `fbc-core-omex` | `write`, `add_to` and `read`, FROG reports in and out of a COMBINE archive |
| `fbc-core-abi` | `run_json`, the JSON contract the command line, Python and JavaScript are built on |

**The exact rational mode.** Every algorithm has a twin that takes a `Mode`:
`tables_with(&model, &model_id, 1.0, Mode::Exact)` gives the same four tables with every number
the correctly rounded value of the optimum. See [Reproducibility](reproducibility.md).

**What a table loses.** A FROG status is `optimal` or `infeasible`, so `tables` collapses every
other outcome into `infeasible`. A caller that needs to tell an unbounded program from a limit or
from numerical trouble calls the algorithms of `fbc-core-algorithms` instead, whose `Status`
keeps the solver's own message.

**A whole report.** The tables are the numbers of a report. The command line's
`fbc-core archive` adds the record of what produced them and writes the COMBINE archive a
curator hands on; [The FROG report](frog.md) shows what is inside it.
