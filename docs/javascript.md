# JavaScript

The same engine, as a WebAssembly module with a wrapper over it. No bundler, no generated glue,
and nothing to configure. It works in a browser and in Node.

```bash
npm install fbc-core
```

```javascript
import { load } from "fbc-core";

const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
const tables = await core.frog(modelText);
```

`load` takes anything that names the module: a URL, a `Request`, a `Response`, or the bytes
themselves. The package exposes the module as `fbc-core/fbc_core.wasm`, so
`import.meta.resolve` finds it wherever the package was installed, without a path relative to
your own file.

## The four analyses

```javascript
await core.fba(modelText, { objective = null, mode = "float" });
await core.fva(modelText, { fractionOfOptimum = 1, reactions = null, objective = null, mode = "float" });
await core.reactionDeletion(modelText, { reactions = null, objective = null, mode = "float" });
await core.geneDeletion(modelText, { genes = null, objective = null, mode = "float" });
await core.frog(modelText, { fractionOfOptimum = 1, mode = "float" });
```

The options are named in JavaScript's convention (`fractionOfOptimum`) and the rows carry the
same fields as in [Python](python.md), because both go through one JSON contract.

## Refusals

A document the engine will not accept rejects with an `FbcCoreError` carrying the engine's own
words:

```javascript
import { FbcCoreError } from "fbc-core";

try {
  await core.fba("<not a model/>");
} catch (error) {
  if (error instanceof FbcCoreError) console.error(error.message);
}
```

A panic in a wasm module is a trap that leaves the instance unusable, so the engine never
panics: every failure is an answer.

## What the module cannot do

The module declares **no imports at all**. It cannot reach a network, a file, a clock or a
random number generator, because there is nothing for it to call. That is checked rather than
claimed: the demo page's test asserts that nothing is fetched once the page has loaded.

This is also why the module is the same 3.06 MB (977 kB gzipped) everywhere, and why a page
that loads it keeps working with the network switched off.
