// A plain static server over docs/demo, for the page test.
//
// It sets no COOP and no COEP header, because that is what a person dropping these files on a
// web host gets, and the page has to work there: a module which needs cross-origin isolation
// needs a cooperating server, which is a backend requirement by another name.

import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "..", "docs", "demo");
const PORT = Number(process.argv[2] ?? 4173);

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".xml": "application/xml; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
};

createServer((request, response) => {
  const asked = new URL(request.url, `http://127.0.0.1:${PORT}`).pathname;
  const file = path.join(ROOT, asked === "/" ? "index.html" : asked);
  // no path may leave the served directory
  if (!file.startsWith(ROOT)) {
    response.writeHead(403).end("outside the served directory");
    return;
  }
  let size;
  try {
    size = statSync(file).size;
  } catch {
    response.writeHead(404).end(`${asked} is not here`);
    return;
  }
  response.writeHead(200, {
    "content-type": TYPES[path.extname(file)] ?? "application/octet-stream",
    "content-length": size,
  });
  createReadStream(file).pipe(response);
}).listen(PORT, "127.0.0.1", () => {
  console.log(`serving ${ROOT} on http://127.0.0.1:${PORT}/`);
});
