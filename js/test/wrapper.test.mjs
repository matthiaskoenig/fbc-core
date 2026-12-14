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
  assert.ok(
    Math.abs(objective[0].value - GROWTH) < 1e-9,
    `${objective[0].value}`,
  );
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
  // The surface is pinned, so adding to it is a deliberate act: every name here is a promise
  // to the page, the Python binding and the command line at once.
  assert.deepEqual(exports, [
    "allocate",
    "archive",
    "archive_contents",
    "deallocate",
    "last_error",
    "memory",
    "run",
  ]);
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
  const rd = await core.reactionDeletion(text, {
    mode: "exact",
    reactions: ["R_PGI"],
  });
  assert.equal(rd.length, 1);
  const gd = await core.geneDeletion(text, {
    mode: "exact",
    genes: ["G_b2276"],
  });
  assert.equal(gd.length, 1);
  const tables = await core.frog(text, { mode: "exact" });
  assert.equal(tables.fva.length, 95);
  assert.equal(tables.gene_deletion.length, 137);
  assert.equal(typeof tables.objective[0].value, "number");
});

// The archive calls. Unlike every other call of the module these answer in bytes, because a
// COMBINE archive is a zip, so the failure path is its own thing and is tested as such.

/** The metadata a report needs, with the digests left to the engine. */
function metadata(about) {
  return {
    frog_version: "0.0.2",
    model_filename: "e_coli_core.xml",
    model_md5: "",
    frog_id: "fbc-core",
    frog_date: "2026-12-08",
    software: {
      frog: {
        name: "fbc-core",
        version: about.version,
        url: "https://github.com/matthiaskoenig/fbc-core",
      },
      solver: { name: about.solver, version: about.solverVersion },
    },
    environment: "node",
  };
}

test("a report written to an archive reads back as the same numbers", async () => {
  const core = await load(wasmBytes());
  const model = modelText();
  const tables = await core.frog(model);

  const bytes = await core.writeArchive({
    filename: "e_coli_core.xml",
    model,
    reports: [{ key: "fbc-core", metadata: metadata(core.about), ...tables }],
  });
  assert.ok(bytes.length > 0);

  const held = await core.readArchive(bytes);
  assert.equal(held.filename, "e_coli_core.xml");
  assert.deepEqual(
    held.reports.map((r) => r.key),
    ["fbc-core"],
  );
  const report = held.reports[0].report;
  assert.equal(report.fva.length, tables.fva.length);
  assert.equal(report.gene_deletion.length, tables.gene_deletion.length);
  // Every value survives; the model column is the one field the archive sets, to the name it
  // gives the document, which the next test is about.
  assert.deepEqual(
    report.objective,
    tables.objective.map((row) => ({ ...row, model: "e_coli_core.xml" })),
  );
});

test("the archive names the model and digests it, rather than trusting the caller", async () => {
  const core = await load(wasmBytes());
  const model = modelText();
  const tables = await core.frog(model);

  // A caller that got the name and the digest wrong: the model column of the engine's tables
  // carries the document's own id, which is not the archive's name for the file, and a report
  // whose two disagree is refused by a FROG comparison.
  const wrong = {
    ...metadata(core.about),
    model_filename: "wrong.xml",
    model_md5: "not a digest",
  };
  const bytes = await core.writeArchive({
    filename: "e_coli_core.xml",
    model,
    reports: [{ key: "fbc-core", metadata: wrong, ...tables }],
  });

  const report = (await core.readArchive(bytes)).reports[0].report;
  assert.equal(report.metadata.model_filename, "e_coli_core.xml");
  assert.match(report.metadata.model_md5, /^[0-9a-f]{32}$/u);
  assert.match(report.metadata.model_sha256, /^[0-9a-f]{64}$/u);
  for (const row of report.objective) {
    assert.equal(row.model, "e_coli_core.xml");
  }
});

test("a second report joins the first rather than replacing the archive", async () => {
  const core = await load(wasmBytes());
  const model = modelText();
  const tables = await core.frog(model);
  const first = await core.writeArchive({
    filename: "e_coli_core.xml",
    model,
    reports: [{ key: "fbc-core", metadata: metadata(core.about), ...tables }],
  });

  const both = await core.writeArchive({
    filename: "e_coli_core.xml",
    model,
    reports: [{ key: "fbc-core-exact", metadata: metadata(core.about), ...tables }],
    into: first,
  });

  const keys = (await core.readArchive(both)).reports.map((r) => r.key).sort();
  assert.deepEqual(keys, ["fbc-core", "fbc-core-exact"]);
});

test("what is not an archive is refused in words, not as empty bytes", async () => {
  const core = await load(wasmBytes());
  await assert.rejects(
    () => core.readArchive(new Uint8Array([1, 2, 3, 4])),
    (e) => {
      assert.ok(e instanceof FbcCoreError);
      assert.ok(e.message.length > 0, "the refusal says something");
      return true;
    },
  );
});

test("the engine says what it is, its solver and that solver's version", async () => {
  const core = await load(wasmBytes());
  const { version } = JSON.parse(
    readFileSync(new URL("../package.json", import.meta.url), "utf8"),
  );
  assert.equal(core.about.version, version);
  assert.equal(core.about.solver, "feasible");
  assert.match(core.about.solverVersion, /^\d+\.\d+\.\d+$/);
  assert.equal(core.about.abiVersion, 1);
  assert.ok(Object.isFrozen(core.about));
});

test("archive writes the engine's own report, dated and with its solver named", async () => {
  const core = await load(wasmBytes());
  const model = modelText();
  const tables = await core.frog(model);

  const bytes = await core.archive(model, tables, {
    filename: "e_coli_core.xml",
    key: "curator",
  });
  const held = await core.readArchive(bytes);
  assert.equal(held.filename, "e_coli_core.xml");
  assert.equal(held.model, model);
  assert.deepEqual(
    held.reports.map((r) => r.key),
    ["curator"],
  );
  const { metadata } = held.reports[0].report;
  assert.deepEqual(metadata.software, {
    frog: {
      name: "fbc-core",
      version: core.about.version,
      url: "https://github.com/matthiaskoenig/fbc-core",
    },
    solver: { name: core.about.solver, version: core.about.solverVersion },
  });
  assert.equal(metadata.frog_date, new Date().toISOString().slice(0, 10));
  assert.match(metadata.environment, /^Node /);
  assert.equal(held.reports[0].report.fva.length, tables.fva.length);
});
