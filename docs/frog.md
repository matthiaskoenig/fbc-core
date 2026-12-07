# The FROG report

[FROG](https://www.ebi.ac.uk/biomodels/curation/frog) is a curation report for a constraint
based model: four tables that together say what the model does, in a form another tool can
reproduce number by number. A report is evidence only if its two sets of numbers were produced
independently, which is what this engine is for.

One call gives all four tables:

```python
tables = fbc_core.frog(model_text)
# dict_keys(['objective', 'fva', 'reaction_deletion', 'gene_deletion'])
```

## The four tables

The column names are the ones the FROG specification fixes, not the engine's internal ones.

=== "objective"

    One row per objective: the optimum itself.

    | Column | What it holds |
    |---|---|
    | `model` | the model's identifier |
    | `objective` | the objective's `fbc:id` |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum |

=== "fva"

    One row per reaction: how far each flux can move while the objective is held at its
    optimum.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `reaction` | the reaction's identifier |
    | `flux` | the reference flux, from the objective's own solution |
    | `status` | `optimal` or `infeasible` |
    | `minimum`, `maximum` | the range the flux can take |
    | `fraction_optimum` | the fraction of the optimum the objective was held at |

=== "reaction_deletion"

    One row per reaction: the optimum with that one reaction knocked out.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `reaction` | the reaction deleted |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum without it |

=== "gene_deletion"

    One row per gene product: the optimum with that one gene knocked out, and with it every
    reaction whose gene association becomes false.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `gene` | the gene product deleted |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum without it |

## Why one call rather than four

Reading the document costs more than any single algorithm: **4.08 ms against 0.75 ms** for the
flux balance analysis itself, on `e_coli_core`. Every call hands the engine the document as
text, so a caller that runs four algorithms pays the reading four times.

`frog` is one call and pays it once, which is the usage that matters. A caller that wants
several analyses of one model would want a handle to a model already read, and the contract
deliberately has none: a handle is state, and state is how two runs stop agreeing.

## A genome scale model

`e_coli_core` is 95 reactions. A published genome scale reconstruction is an order of magnitude
larger, and a FROG report of one is where the cost actually lives: `iJR904`, at 1075 reactions
and 904 genes, is about four thousand solves of one linear program.

That report takes **two to three minutes** on a desktop with twenty hardware threads, in 67 MB
of memory, and it took **22 minutes** before the work described in
[reproducibility](reproducibility.md): the rows of the three per-reaction and per-gene tables
are solved at once on a native build, and presolve no longer re-runs on a solve that starts from
a basis. The run to run spread is wide, 145 s to 176 s across three runs of the same binary on
the same machine, because twenty workers competing for memory bandwidth is not a quiet
measurement. Treat it as a factor of eight, not as a number.

The browser keeps one worker, by choice: threads there would mean shared memory, a worker pool
and a bootstrap fetch, which trades the property the engine exists for against a speedup on a
machine that usually has one core to spare.

## The status of a row

`status` is `optimal` or `infeasible`, and it is the specification's **compound** rule rather
than a single solver status. A flux variability row is optimal when *either* direction solved,
because a bound that exists is a bound even if the other one does not. Both backends of
`fbc_curation` had this wrong
([fbc_curation#110](https://github.com/matthiaskoenig/fbc_curation/issues/110)).

An infeasible row carries no number: the value is absent rather than zero, because zero is a
flux a model can genuinely have.
