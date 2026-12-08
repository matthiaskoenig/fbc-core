// The example of the documentation, run as a reader would run it, so that it cannot rot.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const EXAMPLE = fileURLToPath(new URL("../examples/frog.mjs", import.meta.url));
const MODEL = fileURLToPath(
  new URL("../../crates/model/tests/data/e_coli_core.xml", import.meta.url),
);

test("examples/frog.mjs writes the four tables of e_coli_core", () => {
  const out = execFileSync(process.execPath, [EXAMPLE, MODEL], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 64 * 1024 * 1024,
  });
  const tables = JSON.parse(out);
  assert.deepEqual(Object.keys(tables).sort(), [
    "fva",
    "gene_deletion",
    "objective",
    "reaction_deletion",
  ]);
  assert.equal(tables.objective.length, 1);
  assert.equal(tables.objective[0].status, "optimal");
  // the growth rate cobrapy gives for e_coli_core
  assert.ok(Math.abs(tables.objective[0].value - 0.8739215069684303) < 1e-9);
  assert.equal(tables.fva.length, 95);
  assert.equal(tables.reaction_deletion.length, 95);
  assert.equal(tables.gene_deletion.length, 137);
});
