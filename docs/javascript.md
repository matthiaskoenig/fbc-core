# JavaScript

The same engine, as a WebAssembly module with a wrapper over it. No bundler, no generated glue,
and nothing to configure. It works in a browser and in Node.

```bash
npm install fbc-core
```

<svg class="core-diagram" viewBox="0 0 840 190" xmlns="http://www.w3.org/2000/svg" role="img"
     aria-label="Your code, in a page or in Node, hands the SBML document as text to the wrapper fbc-core.mjs and gets back rows, or an FbcCoreError. The wrapper writes the text as UTF-8 bytes into the memory of the module fbc_core.wasm and calls run, which answers in JSON through the same memory. The module declares no imports: no network, no file, no clock.">
  <defs>
    <marker id="js-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor"/>
    </marker>
    <marker id="js-arrow-accent" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 0 L 10 5 L 0 10 z" fill="var(--cd-accent)"/>
    </marker>
  </defs>
  <g class="cd-step">
    <rect x="16" y="66" width="130" height="50" rx="6"/>
    <text x="81" y="88">your code</text>
    <text class="cd-sub" x="81" y="104">a page or Node</text>
  </g>
  <line x1="150" y1="80" x2="252" y2="80" marker-end="url(#js-arrow)"/>
  <line x1="150" y1="102" x2="252" y2="102" marker-start="url(#js-arrow)"/>
  <text class="cd-sub" x="201" y="72">SBML text</text>
  <text class="cd-sub" x="201" y="120">rows, or an error</text>
  <g class="cd-step cd-active">
    <rect x="256" y="66" width="180" height="50" rx="6"/>
    <text class="cd-mono" x="346" y="88">fbc-core.mjs</text>
    <text class="cd-sub" x="346" y="104">load, frog, fba, fva, ...</text>
  </g>
  <line class="cd-call" x1="440" y1="80" x2="520" y2="80" marker-end="url(#js-arrow-accent)"/>
  <line class="cd-call" x1="440" y1="102" x2="520" y2="102" marker-start="url(#js-arrow-accent)"/>
  <text class="cd-sub" x="480" y="72">UTF-8 bytes</text>
  <text class="cd-sub" x="480" y="120">JSON</text>
  <g class="cd-instance">
    <rect x="524" y="22" width="300" height="140" rx="10"/>
  </g>
  <text class="cd-title" x="674" y="44">fbc_core.wasm, one linear memory</text>
  <g class="cd-module">
    <rect x="540" y="58" width="268" height="64" rx="6"/>
    <text class="cd-mono" x="674" y="85">allocate · run · deallocate</text>
    <text class="cd-sub" x="674" y="103">the engine, behind the JSON contract</text>
  </g>
  <text class="cd-note" x="674" y="146">no imports: no network, no file, no clock</text>
</svg>

## A FROG analysis

The four tables of a FROG report of one SBML model, then the whole report as a COMBINE archive,
in Node. This is
[`js/examples/frog.mjs`](https://github.com/matthiaskoenig/fbc-core/blob/develop/js/examples/frog.mjs),
which CI runs on every commit:

```javascript
import { readFile, writeFile } from "node:fs/promises";
import { basename } from "node:path";
import { load } from "fbc-core";

const [model, output] = process.argv.slice(2);
if (!model || !output) {
  console.error("usage: node frog.mjs <model.xml> <report.omex>");
  process.exit(2);
}

// the module, found wherever the package was installed
const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
const modelText = await readFile(model, "utf8");

// the four tables of a FROG report
const tables = await core.frog(modelText);
for (const row of tables.objective) {
  console.log(
    row.status === "optimal"
      ? `objective ${row.objective}: optimal, ${row.value}`
      : `objective ${row.objective}: infeasible`,
  );
}
console.log(`${tables.fva.length} flux variability rows`);
console.log(`${tables.reaction_deletion.length} reaction deletions`);
console.log(`${tables.gene_deletion.length} gene deletions`);

// the whole report: the tables, and the record of what produced them, beside the model
const archive = await core.archive(modelText, tables, { filename: basename(model) });
await writeFile(output, archive);
const { version, solver, solverVersion } = core.about;
console.log(`${output}: fbc-core ${version}, ${solver} ${solverVersion}`);
```

In a directory where `npm install fbc-core` has run:

```bash
node frog.mjs e_coli_core.xml e_coli_core.omex
```

```text
objective obj: optimal, 0.8739215069684303
95 flux variability rows
95 reaction deletions
137 gene deletions
e_coli_core.omex: fbc-core 0.1.7, feasible 0.5.4
```

`core.archive` dates the report today and records where it ran; its options name the model's
file (`filename`), the report's directory and id (`key`), and override the `date` and the
`environment`. `core.about` says what the engine is - `version`, `solver`, `solverVersion` -
which is what the report's `metadata.json` records.

### In a page

The same call, with the document a person picks. Serve `fbc-core.mjs` and `fbc_core.wasm` beside
the page, and nothing is fetched from anywhere else:

```html
<input type="file" accept=".xml,.sbml">
<script type="module">
  import { load } from "./fbc-core.mjs";

  const core = await load(new URL("./fbc_core.wasm", import.meta.url));
  document.querySelector("input").addEventListener("change", async (event) => {
    const tables = await core.frog(await event.target.files[0].text());
    console.log(tables.objective[0].value);
  });
</script>
```

`load` takes anything that names the module: a URL, a `Request`, a `Response`, or the bytes
themselves. The package exposes the module as `fbc-core/fbc_core.wasm`, so
`import.meta.resolve` finds it wherever the package was installed, without a path relative to
your own file. The [live demo](in-the-browser.md) is a whole page built this way.

## The four analyses

Each option is shown with its default, and every one may be left out:

```javascript
await core.fba(modelText, { objective: null, mode: "float" });
await core.fva(modelText, {
  fractionOfOptimum: 1, reactions: null, objective: null, mode: "float",
});
await core.reactionDeletion(modelText, { reactions: null, objective: null, mode: "float" });
await core.geneDeletion(modelText, { genes: null, objective: null, mode: "float" });
await core.frog(modelText, { fractionOfOptimum: 1, mode: "float" });
```

The options are named in JavaScript's convention (`fractionOfOptimum`) and the rows carry the
same fields as in [Python](python.md), because both go through one JSON contract.

## The model and its archive

| Call | What it does |
|---|---|
| `archive(modelText, tables, options?)` | the engine's own FROG report of the tables, as the bytes of a COMBINE archive |
| `about` | the engine's `version`, its `solver` and `solverVersion`, `abiVersion` and `frogVersion` |
| `describe(modelText)` | what the model holds - its reactions, genes and objectives in document order - without solving anything |
| `writeArchive(spec)` | any FROG reports, with a record of what produced them that the caller writes, into a COMBINE archive, or added to one |
| `readArchive(bytes)` | the model and every FROG report an archive holds |

The archive is laid out by the engine, as described in [The FROG report](frog.md), so an
archive written in a page is the same archive the command line writes.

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

This is also why the module is the same 3.50 MiB (1.14 MiB gzipped) everywhere, and why a page
that loads it keeps working with the network switched off.
