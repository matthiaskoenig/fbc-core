# Rust

The engine is a set of library crates, and the bindings for Python, JavaScript and the command
line are thin layers over them. A Rust program depends on one of them, `fbc-core`, which has the
two calls most callers need and everything else under it.

```toml
[dependencies]
fbc-core = { git = "https://github.com/matthiaskoenig/fbc-core" }
```

The crates are not on crates.io yet, so a project depends on the repository. Add the `tag` of a
release to pin it rather than follow `develop`.

## A FROG analysis

The four tables of a FROG report of one SBML model, then the whole report as a COMBINE archive.
This is
[`crates/core/examples/frog.rs`](https://github.com/matthiaskoenig/fbc-core/blob/develop/crates/core/examples/frog.rs),
which CI runs on every commit:

```rust
use fbc_core::ReportOptions;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(output)) = (args.next(), args.next()) else {
        return Err("usage: frog <model.xml> <report.omex>".into());
    };
    let text = std::fs::read_to_string(&model)?;

    // the four tables of a FROG report
    let tables = fbc_core::frog(&text)?;
    for row in &tables.objective {
        match row.value {
            Some(value) => println!("objective {}: optimal, {value}", row.objective),
            None => println!("objective {}: infeasible", row.objective),
        }
    }
    println!("{} flux variability rows", tables.fva.len());
    println!("{} reaction deletions", tables.reaction_deletion.len());
    println!("{} gene deletions", tables.gene_deletion.len());

    // the whole report: the tables, and the record of what produced them, beside the model
    let filename = Path::new(&model).file_name().and_then(|n| n.to_str());
    let options = ReportOptions::default();
    let archive = fbc_core::archive(filename.unwrap_or("model.xml"), &text, &tables, &options)?;
    std::fs::write(&output, archive)?;
    println!(
        "{output}: fbc-core {}, {} {}",
        fbc_core::VERSION,
        fbc_core::SOLVER,
        fbc_core::SOLVER_VERSION
    );
    Ok(())
}
```

Run it from a checkout of the repository:

```bash
cargo run --release -p fbc-core --example frog -- \
    crates/model/tests/data/e_coli_core.xml e_coli_core.omex
```

```text
objective obj: optimal, 0.8739215069684303
95 flux variability rows
95 reaction deletions
137 gene deletions
e_coli_core.omex: fbc-core 0.1.5, feasible 0.4.0
```

In your own crate, with the one dependency above, the same file is a `src/main.rs` that builds
and runs as it is.

## What the crate offers

| Item | What it is |
|---|---|
| `frog(sbml)` | the four tables: every objective, at 100 % of the optimum, in floating point |
| `frog_with(sbml, fraction, mode)` | the same, at another fraction of the optimum or in `Mode::Exact` |
| `archive(filename, sbml, &tables, &options)` | the whole report as the bytes of a COMBINE archive |
| `ReportOptions` | the report's directory and id (`key`, `fbc-core` by default), its `date` (today) and `environment` (the operating system) |
| `metadata(&options)`, `software()` | the record a report of this engine carries, for a caller that writes its own |
| `VERSION`, `SOLVER`, `SOLVER_VERSION` | the engine's version, and the solver's |
| `read(sbml)` | the model, for one analysis at a time with `algorithms` |
| `Error` | why a document was refused or an archive not written, in words |
| `algorithms`, `model`, `omex` | the crates underneath, for everything else |

**The exact rational mode.** `frog_with(&text, 1.0, Mode::Exact)` gives the same four tables
with every number the correctly rounded value of the optimum. See
[Reproducibility](reproducibility.md).

**What a table loses.** A FROG status is `optimal` or `infeasible`, so `frog` collapses every
other outcome into `infeasible`. A caller that needs to tell an unbounded program from a limit or
from numerical trouble reads the model with `read` and calls `algorithms` instead, whose
`Status` keeps the solver's own message.

**Reading a report back.** `omex::read(&bytes)` gives every FROG report an archive holds, and
`omex::model_in(&bytes)` the model it is about. [The FROG report](frog.md) shows what is inside.

**The solver's version.** `feasible` is linked in rather than installed beside the engine, so
nothing at run time can be asked which version it is. The workspace pins it exactly and
`SOLVER_VERSION` states the pin; a test holds the two, and the lock file, together.
