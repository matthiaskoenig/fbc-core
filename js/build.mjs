// Copies the release module beside the wrapper:
//
//   cargo build -p fbc-core-wasm --release --target wasm32-unknown-unknown
//   node js/build.mjs
//
// The module is a build artifact and is not committed, as in sbmlsim-core: what is committed is
// the source it is built from. Whatever publishes or deploys the wrapper builds it first.

import { execFileSync } from "node:child_process";
import { copyFileSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.join(HERE, "..");
const MODULE = "fbc_core_wasm.wasm";
const AS = "fbc_core.wasm";

/** Where cargo puts its output, which is not always `target/` of the workspace. */
function targetDirectory() {
  const metadata = execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--no-deps"],
    { cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  return JSON.parse(metadata).target_directory;
}

const built = path.join(targetDirectory(), "wasm32-unknown-unknown", "release", MODULE);
try {
  statSync(built);
} catch {
  console.error(
    `${built} is missing. Build it first:\n` +
      "  cargo build -p fbc-core-wasm --release --target wasm32-unknown-unknown",
  );
  process.exit(1);
}

const destination = path.join(HERE, AS);
copyFileSync(built, destination);
const { size } = statSync(destination);
console.log(`${AS}: ${size} bytes (${(size / 1048576).toFixed(2)} MiB)`);
