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

## The status of a row

`status` is `optimal` or `infeasible`, and it is the specification's **compound** rule rather
than a single solver status. A flux variability row is optimal when *either* direction solved,
because a bound that exists is a bound even if the other one does not. Both backends of
`fbc_curation` had this wrong
([fbc_curation#110](https://github.com/matthiaskoenig/fbc_curation/issues/110)).

An infeasible row carries no number: the value is absent rather than zero, because zero is a
flux a model can genuinely have.
