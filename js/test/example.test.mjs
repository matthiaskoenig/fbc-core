// The example of the documentation, run as a reader would run it, so that it cannot rot.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { load } from "../fbc-core.mjs";

const EXAMPLE = fileURLToPath(new URL("../examples/frog.mjs", import.meta.url));
const MODEL = fileURLToPath(
  new URL("../../crates/model/tests/data/e_coli_core.xml", import.meta.url),
);
const WASM = new URL("../fbc_core.wasm", import.meta.url);

test("examples/frog.mjs reports the tables and writes the archive", async () => {
  const directory = mkdtempSync(path.join(tmpdir(), "fbc-core-example-"));
  try {
    const output = path.join(directory, "e_coli_core.omex");
    const printed = execFileSync(process.execPath, [EXAMPLE, MODEL, output], {
      encoding: "utf8",
    });
    assert.match(printed, /^objective obj: optimal, 0\.87392150696843/m);
    assert.match(printed, /^95 flux variability rows$/m);
    assert.match(printed, /^95 reaction deletions$/m);
    assert.match(printed, /^137 gene deletions$/m);

    const core = await load(WASM);
    const held = await core.readArchive(readFileSync(output));
    assert.equal(held.filename, "e_coli_core.xml");
    assert.equal(held.reports.length, 1);
    assert.equal(held.reports[0].report.gene_deletion.length, 137);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
