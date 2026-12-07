// The light benchmark of fbc-core, run in the page.
//
// This is a test before it is a demonstration: if the benchmark cannot run here, the engine has
// not met the requirement it exists for. `js/test/page.spec.mjs` drives this page in headless
// chromium, reads the numbers out of the `data-` attributes written below, and asserts that
// nothing is fetched once the page has loaded.
//
// The page fetches three things, all of them its own: this module, `fbc_core.wasm` and
// `e_coli_core.xml`. The model is vendored beside the page rather than fetched from BiGG or
// BioModels, because a page that needs a third party to answer is not answering by itself.

import { load } from "./fbc-core.mjs";

/** The native figures of the light benchmark, in milliseconds (README.md). */
const NATIVE = {
  read: 4.08,
  fba: 0.75,
  fva: 4.43,
  reactionDeletion: 1.83,
  geneDeletion: 1.8,
  subset: 8.97,
};

/** cobrapy 0.29.1 with GLPK, warm, on the same work and the same machine. */
const COBRAPY = {
  fba: 0.45,
  fva: 2.84,
  reactionDeletion: 1.61,
  geneDeletion: 1.52,
  subset: 6.51,
};

const GROWTH_OF_COBRAPY = 0.8739215069684303;

const status = document.getElementById("status");
const statusText = document.getElementById("status-text");

/** Says what is happening, and in what state. */
function say(text, state = "loading") {
  statusText.textContent = text;
  status.dataset.state = state;
}

/** A millisecond figure, or a dash where there is none. */
function ms(value) {
  return value === null || value === undefined ? "-" : `${value.toFixed(2)} ms`;
}

/** A number as the tables show it, or a dash where the engine had none. */
function num(value) {
  if (value === null || value === undefined) {
    return "-";
  }
  if (value === 0) {
    return "0";
  }
  return Math.abs(value) >= 1e-4 && Math.abs(value) < 1e6
    ? Number(value.toPrecision(6)).toString()
    : value.toExponential(4);
}

/** Builds an element with text and attributes, which keeps the data out of any markup. */
function element(tag, text, attributes = {}) {
  const node = document.createElement(tag);
  if (text !== null) {
    node.textContent = text;
  }
  for (const [name, value] of Object.entries(attributes)) {
    node.setAttribute(name, value);
  }
  return node;
}

/** One row of cells, the first a header. */
function row(cells) {
  const tr = document.createElement("tr");
  for (const [index, cell] of cells.entries()) {
    const node =
      typeof cell === "string" || typeof cell === "number"
        ? element(index === 0 ? "th" : "td", String(cell))
        : cell;
    if (index === 0 && node.tagName === "TH") {
      node.setAttribute("scope", "row");
    }
    if (node.textContent === "-") {
      node.classList.add("miss");
    }
    tr.append(node);
  }
  return tr;
}

/**
 * The benchmark's subset, by the same rule the Rust benchmark uses: the first ten reactions by
 * sorted identifier, and the first eight gene products plus the two named ones.
 *
 * The identifiers are read out of the document with the browser's own XML parser rather than
 * written down here, so that the subset follows the model instead of a fourth copy of a list.
 * Nothing is interpreted: if a name were wrong, the engine would refuse it by name.
 */
function subset(modelText) {
  const fbc = "http://www.sbml.org/sbml/level3/version1/fbc/version2";
  const document_ = new DOMParser().parseFromString(modelText, "application/xml");
  if (document_.querySelector("parsererror") !== null) {
    throw new Error("the document is not well formed XML");
  }
  const reactions = [...document_.getElementsByTagName("reaction")]
    .map((r) => r.getAttribute("id"))
    .filter((id) => id !== null)
    .sort();
  const genes = [...document_.getElementsByTagNameNS(fbc, "geneProduct")]
    .map((g) => g.getAttributeNS(fbc, "id"))
    .filter((id) => id !== null)
    .sort();
  const chosen = genes.slice(0, 8);
  for (const extra of ["G_b2276", "G_b0008"]) {
    if (genes.includes(extra) && !chosen.includes(extra)) {
      chosen.push(extra);
    }
  }
  return { reactions: reactions.slice(0, 10), genes: chosen };
}

/** How many times each step is measured, after one run to warm it. */
const RUNS = 5;

/**
 * Runs `work` once to warm it and then [`RUNS`] times, giving back the best time.
 *
 * The first call into the module is several times slower than the rest, because the engine is
 * compiled as it is first used. Reporting that first call would say more about the browser's
 * compiler than about the algorithm, and the native figures it is compared against are
 * criterion's over hundreds of iterations, warm. The best of a few runs is the closest thing a
 * page can honestly put beside them.
 */
async function timed(work) {
  let value = await work();
  let best = Infinity;
  for (let run = 0; run < RUNS; run += 1) {
    const started = performance.now();
    value = await work();
    best = Math.min(best, performance.now() - started);
  }
  return { value, took: best };
}

/**
 * What one call costs before it computes anything.
 *
 * Every call hands over the document as text, so it is read and the model is built again. This
 * measures that by asking for a reaction the model does not have: the document is read, the
 * model is built, and the request is then refused by name, so what is left out is the solving
 * and nothing else.
 */
async function readCost(core, modelText) {
  const { took } = await timed(async () => {
    try {
      await core.fva(modelText, { reactions: ["R_not_a_reaction"] });
    } catch {
      // the refusal is the measurement
    }
    return null;
  });
  return took;
}

/** The timings table. */
function showTimings(measured, counts) {
  const body = document.getElementById("timing-rows");
  // a difference at or below zero is not a measurement of the algorithm, it is noise of the
  // same size as the read it is taken from, so it is reported as nothing rather than as zero
  const net = (value) => (value - measured.read > 0 ? ms(value - measured.read) : "-");
  const rows = [
    ["Reading the document", ms(measured.read), "-", ms(NATIVE.read), "-"],
    ["Flux balance analysis", ms(measured.fba), net(measured.fba), ms(NATIVE.fba), ms(COBRAPY.fba)],
    [
      `Flux variability, ${counts.reactions} reactions`,
      ms(measured.fva),
      net(measured.fva),
      ms(NATIVE.fva),
      ms(COBRAPY.fva),
    ],
    [
      `Reaction deletion, ${counts.reactions}`,
      ms(measured.reactionDeletion),
      net(measured.reactionDeletion),
      ms(NATIVE.reactionDeletion),
      ms(COBRAPY.reactionDeletion),
    ],
    [
      `Gene deletion, ${counts.genes}`,
      ms(measured.geneDeletion),
      net(measured.geneDeletion),
      ms(NATIVE.geneDeletion),
      ms(COBRAPY.geneDeletion),
    ],
    ["The four FROG tables, one call", ms(measured.frog), net(measured.frog), "-", "-"],
  ];
  for (const cells of rows) {
    body.append(row(cells));
  }
  const subsetNet =
    measured.fba + measured.fva + measured.reactionDeletion + measured.geneDeletion -
    4 * measured.read;
  document
    .getElementById("timing-total")
    .append(
      row([
        "The whole subset",
        ms(measured.subset),
        subsetNet > 0 ? ms(subsetNet) : "-",
        ms(NATIVE.subset),
        ms(COBRAPY.subset),
      ]),
    );
  document.getElementById("timings").hidden = false;
}

/** One table of the report, in a collapsible card. */
function showTable({ title, rows, columns, open = false, attributes = {} }) {
  const card = element("details", null, attributes);
  if (open) {
    card.setAttribute("open", "");
  }
  const summary = element("summary", title);
  summary.append(element("span", `${rows.length} ${rows.length === 1 ? "row" : "rows"}`));
  card.append(summary);

  const scroll = element("div", null, { class: "scroll" });
  const table = document.createElement("table");
  const head = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const column of columns) {
    headRow.append(element("th", column.title, { scope: "col" }));
  }
  head.append(headRow);
  const body = document.createElement("tbody");
  for (const entry of rows) {
    body.append(row(columns.map((column) => column.of(entry))));
  }
  table.append(head, body);
  scroll.append(table);
  card.append(scroll);
  document.getElementById("table-cards").append(card);
  return card;
}

/** The four tables, and the numbers the page test reads back out. */
function showTables(tables) {
  const objective = tables.objective[0];
  showTable({
    title: "Objective",
    rows: tables.objective,
    open: true,
    attributes: { "data-growth": String(objective.value) },
    columns: [
      { title: "Objective", of: (r) => r.objective },
      { title: "Status", of: (r) => r.status },
      { title: "Value", of: (r) => num(r.value) },
    ],
  });
  showTable({
    title: "Flux variability",
    rows: tables.fva,
    attributes: { "data-fva-rows": String(tables.fva.length) },
    columns: [
      { title: "Reaction", of: (r) => r.reaction },
      { title: "Flux", of: (r) => num(r.flux) },
      { title: "Status", of: (r) => r.status },
      { title: "Minimum", of: (r) => num(r.minimum) },
      { title: "Maximum", of: (r) => num(r.maximum) },
    ],
  });
  showTable({
    title: "Reaction deletion",
    rows: tables.reaction_deletion,
    attributes: { "data-reaction-rows": String(tables.reaction_deletion.length) },
    columns: [
      { title: "Reaction", of: (r) => r.reaction },
      { title: "Status", of: (r) => r.status },
      { title: "Value", of: (r) => num(r.value) },
    ],
  });
  const genes = new Map(tables.gene_deletion.map((r) => [r.gene, r.value]));
  showTable({
    title: "Gene deletion",
    rows: tables.gene_deletion,
    attributes: {
      "data-gene-rows": String(tables.gene_deletion.length),
      "data-gene-b2276": String(genes.get("G_b2276")),
      "data-gene-b0008": String(genes.get("G_b0008")),
    },
    columns: [
      { title: "Gene product", of: (r) => r.gene },
      { title: "Status", of: (r) => r.status },
      { title: "Value", of: (r) => num(r.value) },
    ],
  });
  document.getElementById("tables").hidden = false;
}

/** Lets the browser paint before the engine takes the thread. */
function painted() {
  return new Promise((resolve) => {
    requestAnimationFrame(() => setTimeout(resolve, 0));
  });
}

try {
  say("Fetching the model and the engine");
  const [modelText, core] = await Promise.all([
    fetch(new URL("./e_coli_core.xml", import.meta.url)).then((r) => {
      if (!r.ok) {
        throw new Error(`the model could not be fetched: ${r.status}`);
      }
      return r.text();
    }),
    load(new URL("./fbc_core.wasm", import.meta.url)),
  ]);

  const { reactions, genes } = subset(modelText);
  say("Running the light benchmark");
  await painted();

  const read = await readCost(core, modelText);
  const fba = await timed(() => core.fba(modelText));
  const fva = await timed(() => core.fva(modelText, { reactions }));
  const reactionDeletion = await timed(() => core.reactionDeletion(modelText, { reactions }));
  const geneDeletion = await timed(() => core.geneDeletion(modelText, { genes }));
  const frog = await timed(() => core.frog(modelText));

  showTimings({
    read,
    fba: fba.took,
    fva: fva.took,
    reactionDeletion: reactionDeletion.took,
    geneDeletion: geneDeletion.took,
    frog: frog.took,
    subset: fba.took + fva.took + reactionDeletion.took + geneDeletion.took,
  }, { reactions: reactions.length, genes: genes.length });
  showTables(frog.value);

  const growth = frog.value.objective[0].value;
  const agrees = Math.abs(growth - GROWTH_OF_COBRAPY) < 1e-9;
  say(
    agrees
      ? `Done in this tab. The growth rate is ${num(growth)} per hour, which is cobrapy's to 1e-9.`
      : `Done, but the growth rate is ${num(growth)} per hour and cobrapy gives ${GROWTH_OF_COBRAPY}.`,
    agrees ? "done" : "failed",
  );
  document.body.setAttribute("data-done", agrees ? "agrees" : "disagrees");
} catch (error) {
  say(`It did not run: ${error.message}`, "failed");
  throw error;
}
