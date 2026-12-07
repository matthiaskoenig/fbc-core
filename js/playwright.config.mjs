// The page test: one headless chromium against the page as a web host serves it.

import { defineConfig, devices } from "@playwright/test";

const PORT = Number(process.env.FBC_CORE_DEMO_PORT ?? 4173);
const BASE = `http://127.0.0.1:${PORT}/`;

export default defineConfig({
  testDir: "test",
  // the Node tests are `*.test.mjs` and run under `node --test`; these run under playwright
  testMatch: "**/*.spec.mjs",
  reporter: process.env.CI ? "list" : "list",
  // the page does real work, and a cold wasm compile plus a FROG report is not instant
  timeout: 180_000,
  use: { ...devices["Desktop Chrome"], baseURL: BASE },
  webServer: {
    command: `node test/serve.mjs ${PORT}`,
    url: BASE,
    reuseExistingServer: false,
    stdout: "pipe",
    stderr: "pipe",
  },
});
