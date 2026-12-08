# Python

Every call takes the SBML document **as text** and gives back plain lists and dictionaries.
There is no model object to build and no state to carry between calls: the engine reads the
document itself, which is why nothing of another library's reading can reach these numbers.

```python
import fbc_core

model_text = open("e_coli_core.xml").read()

tables = fbc_core.frog(model_text)
print(len(tables["fva"]), "reactions")
print(fbc_core.fba(model_text)[0]["value"])

archive = fbc_core.archive(model_text, tables, filename="e_coli_core.xml")
open("e_coli_core.omex", "wb").write(archive)
```

## The four analyses

```python
fbc_core.fba(model_text, objective=None, mode="float")
fbc_core.fva(model_text, fraction_of_optimum=1.0, reactions=None, objective=None, mode="float")
fbc_core.reaction_deletion(model_text, reactions=None, objective=None, mode="float")
fbc_core.gene_deletion(model_text, genes=None, objective=None, mode="float")
fbc_core.frog(model_text, fraction_of_optimum=1.0, mode="float")
```

`objective` names an objective by its `fbc:id`. `fba` analyses **every** objective in document
order by default, which is what a FROG report asks for; the others use the model's active one.
`reactions` and `genes` restrict the analysis to the identifiers given, and cover everything by
default.

### What the rows carry

| Call | One row per | Fields |
|---|---|---|
| `fba` | objective | `objective_id`, `status`, `value`, `exact_value`, `fluxes` |
| `fva` | reaction | `reaction`, `status`, `flux`, `minimum`, `maximum` |
| `reaction_deletion` | reaction | `id`, `status`, `value` |
| `gene_deletion` | gene product | `id`, `status`, `value` |

`frog` returns the four tables under the keys `objective`, `fva`, `reaction_deletion` and
`gene_deletion`, with the column names the FROG specification fixes rather than the ones above -
see [The FROG report](frog.md).

## The report as an archive

```python
fbc_core.archive(
    model_text, tables, filename="model.xml", key="fbc-core", date=None, environment=None
)
fbc_core.read_archive(data)
```

`archive` writes the whole report as the bytes of a COMBINE archive: the model as its master
entry, and under `./FROG/<key>` the four tables and `metadata.json`, which names this engine and
its solver with their versions. `date` is today and `environment` the platform unless given.
`read_archive` gives back the model's `filename` and text, and every report in the archive with
its `key`, its `metadata` and its four tables. See [The FROG report](frog.md) for the layout.

## Refusals

A document the engine will not accept raises `FbcCoreError` with the engine's own words in it.
There is no error code to check and no partially filled answer to inspect:

```python
try:
    fbc_core.fba("<not a model/>")
except fbc_core.FbcCoreError as error:
    print(error)
```

Nothing a caller can write makes the engine panic. A panic would be an abort of the whole
interpreter in an extension module, so every failure is an answer instead.

## What the package reports about itself

```python
fbc_core.__version__      # the engine's version
fbc_core.SOLVER           # "feasible"
fbc_core.SOLVER_VERSION   # the solver version compiled in
fbc_core.ABI_VERSION      # the version of the JSON contract
```

A FROG report names the software that produced it and the solver that software used, each with
a version, and both fields are required to be present. `feasible` is linked into the wheel
rather than installed beside it, so its version cannot be looked up at run time: the engine pins
it exactly and states the pin, and a test holds the two together.

## Types

The package ships `py.typed` and a stub for its extension module, so a consumer type checks
against real types rather than ignoring the import.
