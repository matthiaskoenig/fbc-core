# fbc-core

FROG curation of SBML `fbc` models in a browser, with no server behind it: flux balance
analysis, flux variability analysis, single reaction deletion and single gene deletion.

The package is a WebAssembly module and a small wrapper around it. The module declares **no
imports at all** - it cannot reach a network, a file or a clock, because there is nothing for it
to call - and it carries no C or C++ code anywhere, so it runs in a page with no cross-origin
isolation and in Node with no native build step.

```bash
npm install fbc-core
```

```javascript
import { load } from "fbc-core";

const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
const tables = await core.frog(modelText);
console.log(tables.objective[0].value, tables.fva.length);

// the whole report, the tables and the record of what produced them, as a COMBINE archive
const archive = await core.archive(modelText, tables, { filename: "e_coli_core.xml" });
```

A whole program that runs a FROG analysis of an SBML file in Node and writes the archive is
[`js/examples/frog.mjs`](https://github.com/matthiaskoenig/fbc-core/blob/develop/js/examples/frog.mjs).

`load` takes the module as a `WebAssembly.Module`, its bytes, a `Response`, or a URL. In a page
a URL is fetched and compiled as it streams; in Node a `file:` URL is read, because Node's
`fetch` does not implement that scheme.

## What you can ask it

Every call takes the SBML document **as text** and returns plain arrays and objects. The engine
holds no state between calls.

| Method | Gives back |
|---|---|
| `fba(modelText, options?)` | one row per objective: its value and the fluxes |
| `fva(modelText, options?)` | one row per reaction: its flux, and the least and greatest it can carry |
| `reactionDeletion(modelText, options?)` | one row per reaction: the objective with it knocked out |
| `geneDeletion(modelText, options?)` | one row per gene product: the objective with it knocked out |
| `frog(modelText, options?)` | all four tables of a FROG report at once |
| `archive(modelText, tables, options?)` | the whole report as the bytes of a COMBINE archive |
| `readArchive(bytes)` | the model and every FROG report an archive holds |
| `about` | the engine's `version`, its `solver` and `solverVersion`, which a report records |

`options` may carry `objective` (an identifier, or the model's active one by default),
`reactions` or `genes` (a subset by identifier, or all of them), `fractionOfOptimum` for `fva`
and `frog`, and `mode`. `archive` takes `filename` (`model.xml`), `key` (`fbc-core`, the
report's directory and id), `date` (today) and `environment` (where it ran).

A refusal is an `FbcCoreError` carrying the engine's own words, never a returned error code:

```javascript
import { FbcCoreError } from "fbc-core";

try {
  await core.fva(modelText, { fractionOfOptimum: -5 });
} catch (e) {
  if (e instanceof FbcCoreError) console.error(e.message);
}
```

## The exact rational mode

`mode: "exact"` solves the same program in exact rational arithmetic rather than floating point,
at about 1.6x the time, so every number is the correctly rounded value of the optimum the solver
reached rather than the endpoint of a float simplex. It is a mode you ask for, never the default.

```javascript
const rows = await core.fba(modelText, { mode: "exact" });
console.log(rows[0].exact_value); // "numerator/denominator"
```

## What it costs

`e_coli_core`, 95 reactions and 137 gene products, in Chromium: the whole four-table FROG report
takes about **102 ms**, reading the document included. Reading the document is about 6 ms of
that and every call pays it, because the contract is text in and text out.

The module is 3.50 MiB, 1.14 MiB gzipped.

## Where the rest is

Source, the Python package, the command line, and what is measured about how far the browser and
the command line agree: <https://github.com/matthiaskoenig/fbc-core>.

MIT.
