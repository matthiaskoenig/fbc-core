// A FROG analysis of an SBML model, from JavaScript: the four tables, and the whole report as a
// COMBINE archive.
//
//   node frog.mjs e_coli_core.xml e_coli_core.omex
//
// In a package that depends on fbc-core this file runs as it is; in this repository, build the
// module first (`js/README.md`).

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
