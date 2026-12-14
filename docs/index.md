# fbc-core

[![ci](https://github.com/matthiaskoenig/fbc-core/actions/workflows/ci.yml/badge.svg)](https://github.com/matthiaskoenig/fbc-core/actions/workflows/ci.yml)
[![docs](https://github.com/matthiaskoenig/fbc-core/actions/workflows/docs.yml/badge.svg)](https://matthiaskoenig.github.io/fbc-core/)
[![PyPI](https://img.shields.io/pypi/v/fbc-core.svg?logo=pypi&logoColor=white&label=PyPI)](https://pypi.org/project/fbc_core/)
[![npm](https://img.shields.io/npm/v/fbc-core.svg?logo=npm&logoColor=white&label=npm)](https://www.npmjs.com/package/fbc-core)
[![python](https://img.shields.io/pypi/pyversions/fbc-core.svg?logo=python&logoColor=white&label=python)](https://pypi.org/project/fbc_core/)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](#license)

A Rust engine for the SBML Level 3 package `fbc` (flux balance constraints) and the four
algorithms a [FROG](https://www.ebi.ac.uk/biomodels/curation/frog) report is made of: flux
balance analysis, flux variability analysis, single reaction deletion and single gene deletion.

It exists to be an **independent witness** of FROG curation. A FROG report is evidence only if
its two sets of numbers were produced independently, so two properties come before speed.

## It runs in the browser

Everything in the core path builds for `wasm32-unknown-unknown`, with no C or C++ dependency
anywhere. The module is 3.50 MiB, 1.14 MiB gzipped, and declares no imports at all: it cannot reach
a network, a file or a clock, because there is nothing for it to call.

A witness that needs a backend is not available to the person checking a model. The
[live demo](in-the-browser.md) curates `e_coli_core` with nothing behind it.

## It is reproducible

One algorithm, one thread, no concurrent racing of methods, the same solver settings in
`wasm32` as natively, and a test that runs a model ten times and asserts the output is
identical. Two native runs are byte for byte the same, and so are two runs in a page.

There is deliberately **no flag that changes the solver's settings**. A caller who could change
them could make a report that does not reproduce, which is the whole point. See
[Reproducibility](reproducibility.md) for how far the browser and the command line agree, and
for the exact rational mode.

## Where the parts come from

Parsing is not here: SBML is read by
[sbmlsim-sbml](https://crates.io/crates/sbmlsim-sbml), and the linear programs are solved by
[feasible](https://crates.io/crates/feasible), a pure-Rust solver. The engine is a stack of
crates: a Rust program uses the top one, `fbc-core`, and every other binding enters through one
JSON contract over it:

<svg class="core-diagram" viewBox="0 0 840 500" xmlns="http://www.w3.org/2000/svg" role="img"
     aria-label="The layers of fbc-core, top to bottom. The command line, the Python wheel, Node and a browser call fbc-core-abi, one JSON contract; a Rust program calls the crate fbc-core directly. fbc-core has the two calls most callers need, frog and archive. Under it fbc-core-frog makes the four tables and the report files, and fbc-core-omex puts them in a COMBINE archive using pymetadata-core. Both rest on fbc-core-algorithms: flux balance, flux variability, reaction and gene deletion. The algorithms solve the linear program of fbc-core-lp with the solver feasible, and the program is built from fbc-core-model, which sbmlsim-sbml reads from the SBML document. There is no C or C++ anywhere, so every crate builds for wasm32-unknown-unknown.">
  <defs>
    <marker id="ix-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor"/>
    </marker>
  </defs>
  <!-- the layers, named on the left -->
  <text class="cd-label" x="16" y="40">callers</text>
  <text class="cd-label" x="16" y="103">contract</text>
  <text class="cd-label" x="16" y="171">library</text>
  <text class="cd-label" x="16" y="239">report</text>
  <text class="cd-label" x="16" y="307">algorithms</text>
  <text class="cd-label" x="16" y="375">linear program</text>
  <text class="cd-label" x="16" y="443">model</text>
  <text class="cd-title" x="742" y="208">pure Rust dependencies</text>
  <!-- the callers -->
  <g class="cd-host">
    <rect x="150" y="20" width="104" height="30" rx="15"/>
    <text x="202" y="40">command line</text>
    <rect x="262" y="20" width="104" height="30" rx="15"/>
    <text x="314" y="40">Python wheel</text>
    <rect x="374" y="20" width="60" height="30" rx="15"/>
    <text x="404" y="40">Node</text>
    <rect x="442" y="20" width="72" height="30" rx="15"/>
    <text x="478" y="40">browser</text>
    <rect x="526" y="20" width="94" height="30" rx="15"/>
    <text x="573" y="40">Rust</text>
  </g>
  <line x1="332" y1="54" x2="332" y2="72" marker-end="url(#ix-arrow)"/>
  <line x1="573" y1="54" x2="573" y2="140" marker-end="url(#ix-arrow)"/>
  <!-- the contract -->
  <g class="cd-step">
    <rect x="150" y="76" width="364" height="44" rx="6"/>
    <text class="cd-mono" x="332" y="95">fbc-core-abi</text>
    <text class="cd-sub" x="332" y="111">one JSON contract: the document in, the answer out</text>
  </g>
  <line x1="332" y1="124" x2="332" y2="140" marker-end="url(#ix-arrow)"/>
  <!-- the library -->
  <g class="cd-step cd-active">
    <rect x="150" y="144" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="163">fbc-core</text>
    <text class="cd-sub" x="385" y="179">frog and archive: the one dependency a Rust program needs</text>
  </g>
  <line x1="264" y1="192" x2="264" y2="208" marker-end="url(#ix-arrow)"/>
  <line x1="506" y1="192" x2="506" y2="208" marker-end="url(#ix-arrow)"/>
  <!-- the report -->
  <g class="cd-module">
    <rect x="150" y="212" width="228" height="44" rx="6"/>
    <text class="cd-mono" x="264" y="231">fbc-core-frog</text>
    <text class="cd-sub" x="264" y="247">the four tables, the report files</text>
    <rect x="392" y="212" width="228" height="44" rx="6"/>
    <text class="cd-mono" x="506" y="231">fbc-core-omex</text>
    <text class="cd-sub" x="506" y="247">the COMBINE archive</text>
  </g>
  <line x1="390" y1="234" x2="382" y2="234" marker-end="url(#ix-arrow)"/>
  <line x1="264" y1="260" x2="264" y2="276" marker-end="url(#ix-arrow)"/>
  <!-- the algorithms -->
  <g class="cd-module">
    <rect x="150" y="280" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="299">fbc-core-algorithms</text>
    <text class="cd-sub" x="385" y="315">flux balance, flux variability, reaction and gene deletion</text>
  </g>
  <line x1="385" y1="328" x2="385" y2="344" marker-end="url(#ix-arrow)"/>
  <!-- the linear program -->
  <g class="cd-module">
    <rect x="150" y="348" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="367">fbc-core-lp</text>
    <text class="cd-sub" x="385" y="383">the flux balance linear program, the one place the solver is named</text>
  </g>
  <line x1="385" y1="396" x2="385" y2="412" marker-end="url(#ix-arrow)"/>
  <!-- the model -->
  <g class="cd-module">
    <rect x="150" y="416" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="435">fbc-core-model</text>
    <text class="cd-sub" x="385" y="451">identifiers, stoichiometry, resolved flux bounds, gene associations</text>
  </g>
  <!-- what comes from elsewhere -->
  <g class="cd-artifact">
    <rect x="660" y="216" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="239">pymetadata-core</text>
    <rect x="660" y="352" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="370">feasible</text>
    <text class="cd-sub" x="742" y="383">pinned exactly</text>
    <rect x="660" y="420" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="443">sbmlsim-sbml</text>
  </g>
  <line x1="620" y1="234" x2="654" y2="234" marker-end="url(#ix-arrow)"/>
  <line x1="620" y1="370" x2="654" y2="370" marker-end="url(#ix-arrow)"/>
  <line x1="620" y1="438" x2="654" y2="438" marker-end="url(#ix-arrow)"/>
  <text class="cd-note" x="420" y="490">no C or C++ anywhere: every crate builds for wasm32-unknown-unknown</text>
</svg>

| Crate | What it does |
|---|---|
| `fbc-core` | the one dependency a Rust program needs: `frog`, `archive`, and everything below |
| `fbc-core-model` | the model: identifiers, stoichiometry, resolved flux bounds, gene associations |
| `fbc-core-lp` | the flux balance linear program, the only place `feasible` is named |
| `fbc-core-algorithms` | flux balance analysis, flux variability, reaction and gene deletion |
| `fbc-core-frog` | the four FROG tables as plain data, and the files of a report |
| `fbc-core-omex` | FROG reports in and out of a COMBINE archive |
| `fbc-core-abi` | the JSON contract all three bindings are built on |

All three bindings go through one JSON contract, so they cannot disagree about what an answer
looks like. Nothing a caller can write makes the engine panic: a panic is an abort in a Python
extension and a trap in a wasm module, so every failure is an answer instead.

## A FROG analysis

The same two steps in every language: the four tables of a FROG report of `e_coli_core.xml`,
then the whole report - the tables and the record of what produced them, which names fbc-core
and its solver with their versions - as a COMBINE archive. [Rust](rust.md) and
[JavaScript](javascript.md) each have a whole example program to start from.

=== "Rust"

    ```toml
    [dependencies]
    fbc-core = { git = "https://github.com/matthiaskoenig/fbc-core" }
    ```

    ```rust
    let text = std::fs::read_to_string("e_coli_core.xml")?;

    let tables = fbc_core::frog(&text)?;

    let options = fbc_core::ReportOptions::default();
    let archive = fbc_core::archive("e_coli_core.xml", &text, &tables, &options)?;
    std::fs::write("e_coli_core.omex", archive)?;
    ```

=== "JavaScript"

    ```javascript
    import { readFile, writeFile } from "node:fs/promises";
    import { load } from "fbc-core";

    const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
    const modelText = await readFile("e_coli_core.xml", "utf8");

    const tables = await core.frog(modelText);

    const archive = await core.archive(modelText, tables, { filename: "e_coli_core.xml" });
    await writeFile("e_coli_core.omex", archive);
    ```

=== "Python"

    ```python
    import fbc_core

    model_text = open("e_coli_core.xml").read()

    tables = fbc_core.frog(model_text)

    archive = fbc_core.archive(model_text, tables, filename="e_coli_core.xml")
    open("e_coli_core.omex", "wb").write(archive)
    ```

=== "Command line"

    ```bash
    fbc-core archive e_coli_core.xml -o e_coli_core.omex
    ```

## Who uses it

[fbc_curation](https://github.com/matthiaskoenig/fbc_curation) depends on it as its second FROG
backend, beside cobrapy. The two share no code and no solver, which is what makes the comparison
between them worth making.

## License

- Source code: [MIT](https://opensource.org/license/MIT)
- Documentation: [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)

The module, the wheel and the command line link third-party Rust crates, all under permissive
licenses: MIT, MIT OR Apache-2.0 (among them the solver `feasible`), and Zlib (`zlib-rs`, the
compression of the COMBINE archive). `sbmlsim-sbml` and `pymetadata-core` are MIT.

## Funding

Matthias König (MK) was supported by the Federal Ministry of Education and Research (BMBF,
Germany) within the research network Systems Medicine of the Liver (LiSyM, grant number
031L0054). MK is supported by the Federal Ministry of Education and Research (BMBF, Germany)
within ATLAS by grant number 031L0304B and by the German Research Foundation (DFG) within the
Research Unit Program FOR 5151 QuaLiPerF (Quantifying Liver Perfusion-Function Relationship in
Complex Resection - A Systems Medicine Approach) by grant number 436883643 and by grant number
465194077 (Priority Programme SPP 2311, Subproject SimLivA).

© 2026 Matthias König
