// The browser requirement, tested rather than demonstrated.
//
// This is the one test that answers the question the whole engine exists for: can a person
// check a model in a browser, with nothing behind the page? It loads the page from a plain
// static server with no cross-origin isolation, waits for the report, checks the numbers
// against the ones cobrapy gives, and checks that nothing was fetched while the work ran.

import { expect, test } from "@playwright/test";

const GROWTH = 0.8739215069684303;

test("the page runs the light benchmark client-side", async ({ page, baseURL }) => {
  const requests = [];
  page.on("request", (r) => requests.push({ url: r.url(), at: Date.now() }));
  const failures = [];
  page.on("pageerror", (e) => failures.push(String(e)));

  await page.goto("/");
  await page.waitForSelector("[data-done]");
  const done = Date.now();

  expect(failures).toEqual([]);

  // the numbers are the engine's, in a real page
  const growth = Number(await page.getAttribute("[data-growth]", "data-growth"));
  expect(Math.abs(growth - GROWTH)).toBeLessThan(1e-9);
  expect(await page.getAttribute("[data-gene-rows]", "data-gene-rows")).toBe("137");
  expect(await page.getAttribute("[data-fva-rows]", "data-fva-rows")).toBe("95");
  expect(await page.getAttribute("[data-reaction-rows]", "data-reaction-rows")).toBe("95");

  // the two gene products cameo got silently wrong: one subunit joined by `and`, so its loss
  // is lethal, and one isozyme joined by `or`, so its loss changes nothing
  const lethal = Number(await page.getAttribute("[data-gene-b2276]", "data-gene-b2276"));
  const harmless = Number(await page.getAttribute("[data-gene-b0008]", "data-gene-b0008"));
  expect(lethal).toBeLessThan(0.5);
  expect(Math.abs(harmless - growth)).toBeLessThan(1e-9);

  // Review Focus 5: nothing is fetched from anywhere but this page's own origin, and nothing
  // at all once the report is on the page. A witness which phones home is not client side.
  const foreign = requests.map((r) => r.url).filter((u) => !u.startsWith(baseURL));
  expect(foreign).toEqual([]);
  await page.waitForTimeout(500);
  const afterwards = requests.filter((r) => r.at > done).map((r) => r.url);
  expect(afterwards).toEqual([]);
});

test("the page needs no cross-origin isolation", async ({ page }) => {
  // served with no COOP and no COEP header, which is what a plain web host gives: a module
  // which needed isolation would need a cooperating server, and that is a backend again
  await page.goto("/");
  await page.waitForSelector("[data-done]");
  expect(await page.evaluate(() => globalThis.crossOriginIsolated)).toBe(false);
  expect(await page.evaluate(() => typeof SharedArrayBuffer)).toBe("undefined");
});
