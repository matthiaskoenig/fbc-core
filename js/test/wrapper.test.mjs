// The wrapper over the wasm module, under Node. The same code runs in a browser: there is no
// bundler and no generated glue, so what Node instantiates here is what a page instantiates.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { FbcCoreError, load } from "../fbc-core.mjs";

const WASM = fileURLToPath(new URL("../fbc_core.wasm", import.meta.url));
const MODEL = fileURLToPath(
  new URL("../../crates/model/tests/data/e_coli_core.xml", import.meta.url),
);

/** The module's bytes, built by `node js/build.mjs`. */
function wasmBytes() {
  try {
    return readFileSync(WASM);
  } catch {
    assert.fail(
      `${WASM} is missing: build it with ` +
        "`cargo build -p fbc-core-wasm --release --target wasm32-unknown-unknown` " +
        "and `node js/build.mjs`",
    );
  }
}

function modelText() {
  return readFileSync(MODEL, "utf8");
}

const GROWTH = 0.8739215069684303;

test("the growth rate matches cobrapy", async () => {
  const core = await load(wasmBytes());
  const objective = await core.fba(modelText());
  assert.ok(Math.abs(objective[0].value - GROWTH) < 1e-9, `${objective[0].value}`);
  assert.equal(objective[0].status, "optimal");
  // the rows are the engine's own JSON, so their keys are the contract's
  assert.equal(objective[0].exact_value, null);
});

test("the four tables come back whole", async () => {
  const core = await load(wasmBytes());
  const tables = await core.frog(modelText());
  assert.equal(tables.objective.length, 1);
  assert.equal(tables.fva.length, 95);
  assert.equal(tables.reaction_deletion.length, 95);
  assert.equal(tables.gene_deletion.length, 137);
});

test("an unknown reaction throws with its name", async () => {
  // Review Focus 4: the module answers rather than trapping, and the wrapper turns that answer
  // into the exception a JavaScript caller expects, with the engine's own words in it
  const core = await load(wasmBytes());
  await assert.rejects(() => core.fva(modelText(), { reactions: ["R_nope"] }), {
    name: "FbcCoreError",
    message: /R_nope/,
  });
});

test("a model the reader refuses throws with its reason", async () => {
  const core = await load(wasmBytes());
  await assert.rejects(() => core.fba("<not-sbml/>"), FbcCoreError);
});

test("two loads of one module give identical output", async () => {
  const bytes = wasmBytes();
  const first = await (await load(bytes)).frog(modelText());
  const second = await (await load(bytes)).frog(modelText());
  assert.equal(JSON.stringify(first), JSON.stringify(second));
});

test("one instance answers call after call", async () => {
  // Every call allocates in the module's memory, and memory that grows detaches every
  // ArrayBuffer onto it. A wrapper which held a view across a call would read freed or wrong
  // bytes from the second call on, which is the one bug this file exists to catch.
  const core = await load(wasmBytes());
  const growth = async () => (await core.fba(modelText()))[0].value;
  const before = await growth();
  const tables = await core.frog(modelText());
  const after = await growth();
  assert.equal(before, after);
  assert.equal(tables.gene_deletion.length, 137);
  assert.ok(Math.abs(after - GROWTH) < 1e-9);
});

test("the module calls nothing of the outside", async () => {
  // the hard requirement of the whole engine, shown rather than argued: a module with no
  // imports cannot reach a network, a file or a clock, whatever a page gives it
  const module = new WebAssembly.Module(wasmBytes());
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const exports = WebAssembly.Module.exports(module)
    .map((e) => e.name)
    .sort();
  assert.deepEqual(exports, ["allocate", "deallocate", "memory", "run"]);
});

test("the module loads from a file URL, which is the URL Node has", async () => {
  // the header of fbc-core.mjs shows `load(new URL(...))` and package.json says this runs in
  // Node, but Node's fetch has no `file:` scheme: the documented path and the tested path were
  // different paths until this test
  const core = await load(new URL("../fbc_core.wasm", import.meta.url));
  const rows = await core.fba(modelText());
  assert.ok(Math.abs(rows[0].value - GROWTH) < 1e-9, `${rows[0].value}`);
});

test("the module loads from a file path as a string", async () => {
  const core = await load(new URL("../fbc_core.wasm", import.meta.url).href);
  assert.equal((await core.frog(modelText())).fva.length, 95);
});

test("a caller in JavaScript can ask for the exact rational mode", async () => {
  // mode: "exact" was reachable from the command line and from Python and pinned by a test in
  // both, but nothing here passed it, so the one surface the browser requirement rests on was
  // the one surface where the alternative mode was never exercised
  const core = await load(wasmBytes());
  const exact = await core.fba(modelText(), { mode: "exact" });
  assert.equal(typeof exact[0].exact_value, "string");
  assert.match(exact[0].exact_value, /^-?\d+\/\d+$/);
  // the f64 the rational rounds to is the same number the float mode reports
  assert.ok(Math.abs(exact[0].value - GROWTH) < 1e-9, `${exact[0].value}`);

  const float = await core.fba(modelText());
  assert.equal(float[0].exact_value, null);
});

test("every method takes the exact mode, and the tables keep their shape", async () => {
  const core = await load(wasmBytes());
  const text = modelText();
  const fva = await core.fva(text, { mode: "exact", reactions: ["R_PGI"] });
  assert.equal(fva.length, 1);
  assert.equal(fva[0].reaction, "R_PGI");
  const rd = await core.reactionDeletion(text, { mode: "exact", reactions: ["R_PGI"] });
  assert.equal(rd.length, 1);
  const gd = await core.geneDeletion(text, { mode: "exact", genes: ["G_b2276"] });
  assert.equal(gd.length, 1);
  const tables = await core.frog(text, { mode: "exact" });
  assert.equal(tables.fva.length, 95);
  assert.equal(tables.gene_deletion.length, 137);
  assert.equal(typeof tables.objective[0].value, "number");
});
