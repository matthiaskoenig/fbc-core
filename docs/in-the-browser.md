# In the browser

[**Open the live demo**](demo/index.html){ .md-button .md-button--primary }

The page curates `e_coli_core` with **nothing behind it**. There is no server, no API call and
no backend: the WebAssembly module is loaded into the page and every number on screen is
computed there.

## What it proves

The module declares no imports at all, so it cannot reach a network, a file or a clock. The
Playwright test that drives this same page in headless chromium asserts that **nothing is
fetched** once the page has loaded - so the claim is checked on every commit rather than
believed.

Switch your network off and reload: it keeps working.

## What it costs

| | in the browser | natively |
|---|---|---|
| the light benchmark | 13.2 ms | 8.97 ms |
| the whole four-table FROG report of `e_coli_core` | the page reports it | 30 ms |

The page times its own run, including the complete report, on the machine it is open on.
The timing table above predates the solver update in fbc-core 0.1.7.

The module is 3.50 MiB, 1.14 MiB gzipped. That is the whole download: a person checking a model
needs a page, not an account on a service.

## Where the numbers come from

The same engine as the [command line](cli.md) and the [Python package](python.md), through the
same JSON contract. How closely the browser and the native binary agree is measured report by
report - see [Reproducibility](reproducibility.md).
