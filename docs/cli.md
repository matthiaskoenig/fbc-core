# Command line

One subcommand per algorithm. Each writes JSON to standard output and exits **0** for a result
and **1** for a refusal, whose reason also goes to standard error. That means a shell script can
tell a result from a refusal without parsing anything.

```bash
cargo install --git https://github.com/matthiaskoenig/fbc-core fbc-core-cli
```

```bash
fbc-core frog e_coli_core.xml > e_coli_core.frog.json
fbc-core fba e_coli_core.xml --exact
fbc-core fva e_coli_core.xml --reaction R_ACALD --fraction 0.9
fbc-core reaction-deletion e_coli_core.xml --reaction R_PFK
fbc-core gene-deletion e_coli_core.xml --gene G_b2276
```

## The subcommands

| Command | What it does |
|---|---|
| `frog` | all four FROG tables of the model |
| `fba` | flux balance analysis of every objective, or of the one named |
| `fva` | flux variability of a subset of reactions, or of every reaction |
| `reaction-deletion` | single deletion of a subset of reactions, or of every reaction |
| `gene-deletion` | single deletion of a subset of gene products, or of every gene product |

## The flags

| Flag | Where | What it means |
|---|---|---|
| `--objective <ID>` | all but `frog` | the `fbc:id` of the objective; the model's active one by default |
| `--fraction <F>` | `frog`, `fva` | the fraction of the optimum the objective is held at; `1` by default |
| `--reaction <ID>` | `fva`, `reaction-deletion` | a reaction to analyse; repeat for more |
| `--gene <ID>` | `gene-deletion` | a gene product to analyse; repeat for more |
| `--exact` | all | solve in exact rational arithmetic rather than floating point |

`--exact` is on **every** subcommand, including `frog`. See
[Reproducibility](reproducibility.md) for what it changes and what it costs.

!!! note "A negative number needs the `=` form"

    `--fraction -5` is read by the argument parser as a missing value followed by an unknown
    flag, and refused before the engine sees it. Write `--fraction=-5` to have the engine
    refuse it on its own terms.
