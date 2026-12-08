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
anywhere. The module is 3.52 MB, 1.15 MB gzipped, and declares no imports at all: it cannot reach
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
crates, and every binding enters it through the same contract:

<svg class="core-diagram" viewBox="0 0 840 430" xmlns="http://www.w3.org/2000/svg" role="img"
     aria-label="The layers of fbc-core, top to bottom. The hosts - the command line, the Python wheel, Node and a browser - all call fbc-core-abi, one JSON contract. Under it fbc-core-frog makes the four tables and the report files, and fbc-core-omex puts them in a COMBINE archive using pymetadata-core. Both rest on fbc-core-algorithms: flux balance, flux variability, reaction and gene deletion. The algorithms solve the linear program of fbc-core-lp with the solver feasible, and the program is built from fbc-core-model, which sbmlsim-sbml reads from the SBML document. There is no C or C++ anywhere, so every crate builds for wasm32-unknown-unknown.">
  <defs>
    <marker id="ix-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor"/>
    </marker>
  </defs>
  <!-- the layers, named on the left -->
  <text class="cd-label" x="16" y="40">hosts</text>
  <text class="cd-label" x="16" y="103">contract</text>
  <text class="cd-label" x="16" y="171">report</text>
  <text class="cd-label" x="16" y="239">algorithms</text>
  <text class="cd-label" x="16" y="307">linear program</text>
  <text class="cd-label" x="16" y="375">model</text>
  <text class="cd-title" x="742" y="140">pure Rust dependencies</text>
  <!-- the hosts -->
  <g class="cd-host">
    <rect x="150" y="20" width="116" height="30" rx="15"/>
    <text x="208" y="40">command line</text>
    <rect x="278" y="20" width="126" height="30" rx="15"/>
    <text x="341" y="40">Python wheel</text>
    <rect x="416" y="20" width="90" height="30" rx="15"/>
    <text x="461" y="40">Node</text>
    <rect x="518" y="20" width="102" height="30" rx="15"/>
    <text x="569" y="40">browser</text>
  </g>
  <line x1="385" y1="54" x2="385" y2="72" marker-end="url(#ix-arrow)"/>
  <!-- the contract -->
  <g class="cd-step cd-active">
    <rect x="150" y="76" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="95">fbc-core-abi</text>
    <text class="cd-sub" x="385" y="111">one JSON contract: the document in, the answer out, never a panic</text>
  </g>
  <line x1="264" y1="124" x2="264" y2="140" marker-end="url(#ix-arrow)"/>
  <line x1="506" y1="124" x2="506" y2="140" marker-end="url(#ix-arrow)"/>
  <!-- the report -->
  <g class="cd-module">
    <rect x="150" y="144" width="228" height="44" rx="6"/>
    <text class="cd-mono" x="264" y="163">fbc-core-frog</text>
    <text class="cd-sub" x="264" y="179">the four tables, the report files</text>
    <rect x="392" y="144" width="228" height="44" rx="6"/>
    <text class="cd-mono" x="506" y="163">fbc-core-omex</text>
    <text class="cd-sub" x="506" y="179">the COMBINE archive</text>
  </g>
  <line x1="378" y1="166" x2="388" y2="166" marker-end="url(#ix-arrow)" transform="rotate(180 383 166)"/>
  <line x1="264" y1="192" x2="264" y2="208" marker-end="url(#ix-arrow)"/>
  <!-- the algorithms -->
  <g class="cd-module">
    <rect x="150" y="212" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="231">fbc-core-algorithms</text>
    <text class="cd-sub" x="385" y="247">flux balance, flux variability, reaction and gene deletion</text>
  </g>
  <line x1="385" y1="260" x2="385" y2="276" marker-end="url(#ix-arrow)"/>
  <!-- the linear program -->
  <g class="cd-module">
    <rect x="150" y="280" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="299">fbc-core-lp</text>
    <text class="cd-sub" x="385" y="315">the flux balance linear program, the one place the solver is named</text>
  </g>
  <line x1="385" y1="328" x2="385" y2="344" marker-end="url(#ix-arrow)"/>
  <!-- the model -->
  <g class="cd-module">
    <rect x="150" y="348" width="470" height="44" rx="6"/>
    <text class="cd-mono" x="385" y="367">fbc-core-model</text>
    <text class="cd-sub" x="385" y="383">identifiers, stoichiometry, resolved flux bounds, gene associations</text>
  </g>
  <!-- what comes from elsewhere -->
  <g class="cd-artifact">
    <rect x="660" y="148" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="171">pymetadata-core</text>
    <rect x="660" y="284" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="307">feasible</text>
    <rect x="660" y="352" width="164" height="36" rx="4"/>
    <text class="cd-mono" x="742" y="375">sbmlsim-sbml</text>
  </g>
  <line x1="620" y1="166" x2="654" y2="166" marker-end="url(#ix-arrow)"/>
  <line x1="620" y1="302" x2="654" y2="302" marker-end="url(#ix-arrow)"/>
  <line x1="620" y1="370" x2="654" y2="370" marker-end="url(#ix-arrow)"/>
  <text class="cd-note" x="420" y="420">no C or C++ anywhere: every crate builds for wasm32-unknown-unknown</text>
</svg>

| Crate | What it does |
|---|---|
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

The four tables of a FROG report of `e_coli_core.xml`, in each of the ways to run the engine.
[Rust](rust.md) and [JavaScript](javascript.md) each have a whole example program to start from.

=== "Rust"

    ```rust
    let text = std::fs::read_to_string("e_coli_core.xml")?;
    let document = sbmlsim_sbml::read(&text)?;
    let model = fbc_core_model::FbcModel::from_sbml(&document.model)?;
    let frog = fbc_core_frog::tables(&model, "e_coli_core", 1.0);
    ```

=== "JavaScript"

    ```javascript
    import { readFile } from "node:fs/promises";
    import { load } from "fbc-core";

    const core = await load(import.meta.resolve("fbc-core/fbc_core.wasm"));
    const tables = await core.frog(await readFile("e_coli_core.xml", "utf8"));
    ```

=== "Python"

    ```python
    import fbc_core

    tables = fbc_core.frog(open("e_coli_core.xml").read())
    ```

=== "Command line"

    ```bash
    fbc-core frog e_coli_core.xml > e_coli_core.frog.json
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
