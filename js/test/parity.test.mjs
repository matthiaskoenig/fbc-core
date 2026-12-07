// The module that ships against the binary that ships.
//
// The whole programme rests on one claim: a FROG report made in a page is the same report the
// command line makes, not an approximation of it. Everything else in CI tests `wasm32-wasip1`,
// which is not what a browser runs. This runs the real `fbc_core.wasm` and the real native
// binary over the same document and compares every number in all four tables.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { load } from "../fbc-core.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.join(HERE, "..", "..");
const MODEL = path.join(ROOT, "crates", "model", "tests", "data", "e_coli_core.xml");
const WASM = path.join(HERE, "..", "fbc_core.wasm");

/** The native binary, wherever cargo was configured to put it. */
function binary() {
  const metadata = execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  return path.join(JSON.parse(metadata).target_directory, "release", "fbc-core");
}

/** The four tables as the command line gives them. */
function native(mode) {
  const args = ["frog", MODEL];
  if (mode === "exact") {
    args.push("--exact");
  }
  const out = execFileSync(binary(), args, { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  return JSON.parse(out).result.ok;
}

/** Every numeric leaf of a value, by its path, so two reports compare field by field. */
function numbers(value, at = "", into = new Map()) {
  if (typeof value === "number") {
    into.set(at, value);
  } else if (Array.isArray(value)) {
    value.forEach((v, i) => numbers(v, `${at}[${i}]`, into));
  } else if (value !== null && typeof value === "object") {
    for (const [key, v] of Object.entries(value)) {
      numbers(v, at === "" ? key : `${at}.${key}`, into);
    }
  }
  return into;
}

/** Everything the two reports disagree about, worst first. */
function differences(left, right) {
  const a = numbers(left);
  const b = numbers(right);
  assert.deepEqual([...a.keys()].sort(), [...b.keys()].sort(), "the two reports have the same shape");
  const out = [];
  for (const [key, x] of a) {
    const y = b.get(key);
    if (Object.is(x, y)) {
      continue;
    }
    const scale = Math.max(Math.abs(x), Math.abs(y));
    out.push({ key, x, y, relative: scale === 0 ? Infinity : Math.abs(x - y) / scale });
  }
  return out.sort((p, q) => q.relative - p.relative);
}

/**
 * How far the browser's numbers may be from the command line's.
 *
 * Not zero, and that is a finding rather than a choice: the `wasm32-unknown-unknown` module and
 * the native binary disagree about a handful of flux variability bounds by one or two units in
 * the last place. The native build and `wasm32-wasip1` under wasmtime are bit for bit identical,
 * so the gap is between the two wasm builds, and it is about 1e-16 relative, a hundred million
 * times inside the 1e-6 a FROG report is compared at. This bound exists to catch the gap
 * widening into one that would change a verdict.
 */
const TOLERANCE = 1e-12;

for (const mode of ["float", "exact"]) {
  test(`the module a page runs agrees with the command line to within an ulp, ${mode} mode`, async () => {
    const core = await load(readFileSync(WASM));
    const text = readFileSync(MODEL, "utf8");
    const browser = await core.frog(text, { mode });
    const found = differences(native(mode), browser);
    const worst = found[0];
    assert.ok(
      worst === undefined || worst.relative < TOLERANCE,
      `${found.length} of ${numbers(browser).size} numbers differ, worst ${worst?.key} ` +
        `${worst?.x} against ${worst?.y}, relative ${worst?.relative}`,
    );
  });
}

test("the objective a FROG report is read for is bit for bit the same", async () => {
  // the growth rate is the number every comparison of two reports starts from, and no
  // difference in it is acceptable at any size
  const core = await load(readFileSync(WASM));
  const text = readFileSync(MODEL, "utf8");
  for (const mode of ["float", "exact"]) {
    const here = (await core.frog(text, { mode })).objective[0].value;
    const there = native(mode).objective[0].value;
    assert.ok(Object.is(here, there), `${mode}: ${here} against ${there}`);
  }
});
