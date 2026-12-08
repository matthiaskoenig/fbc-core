// A FROG analysis of an SBML model, from JavaScript: the four tables of a FROG report.
//
//   node js/examples/frog.mjs crates/model/tests/data/e_coli_core.xml > e_coli_core.frog.json
//
// The tables go to standard output as JSON, and a summary of them to standard error. In a
// package that depends on fbc-core this file runs as it is; in this repository, build the
// module first (`js/README.md`).

import { readFile } from "node:fs/promises";
import { load } from "fbc-core";

const path = process.argv[2];
if (!path) {
  console.error("usage: node frog.mjs <model.xml>");
  process.exit(2);
}

// the module, found wherever the package was installed
const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));

// every objective, at 100 % of the optimum in the flux variability table
const modelText = await readFile(path, "utf8");
const tables = await core.frog(modelText, { fractionOfOptimum: 1 });

for (const row of tables.objective) {
  console.error(
    row.status === "optimal"
      ? `objective ${row.objective}: optimal, ${row.value}`
      : `objective ${row.objective}: infeasible`,
  );
}
console.error(`${tables.fva.length} flux variability rows`);
console.error(`${tables.reaction_deletion.length} reaction deletions`);
console.error(`${tables.gene_deletion.length} gene deletions`);

console.log(JSON.stringify(tables, null, 2));
