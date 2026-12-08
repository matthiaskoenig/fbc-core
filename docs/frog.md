# The FROG report

[FROG](https://www.ebi.ac.uk/biomodels/curation/frog) is a curation report for a constraint
based model: four tables that together say what the model does, in a form another tool can
reproduce number by number. A report is evidence only if its two sets of numbers were produced
independently, which is what this engine is for.

One call gives all four tables, and a report is those tables with the record of what produced
them. Handed on, it is a COMBINE archive that carries the model beside it:

<svg class="core-diagram" viewBox="0 0 840 350" xmlns="http://www.w3.org/2000/svg" role="img"
     aria-label="A FROG report of e_coli_core.xml. The document goes into one call, frog, which runs flux balance analysis, flux variability, gene deletion and reaction deletion, and each analysis writes one table: 01_objective.tsv, 02_fva.tsv, 03_gene_deletion.tsv and 04_reaction_deletion.tsv. The record of what produced the report - the date, the curator and the software - becomes metadata.json. All of it goes into a COMBINE archive, e_coli_core.omex, with the manifest, the model itself as the master entry, and the report under FROG/fbc-core/.">
  <defs>
    <marker id="fr-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
      <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor"/>
    </marker>
  </defs>
  <!-- what goes in -->
  <g class="cd-step">
    <rect x="16" y="82" width="180" height="36" rx="6"/>
    <text class="cd-mono" x="106" y="105">e_coli_core.xml</text>
  </g>
  <g class="cd-step">
    <rect x="16" y="144" width="180" height="40" rx="6"/>
    <text x="106" y="161">the record</text>
    <text class="cd-sub" x="106" y="176">date, curator, software</text>
  </g>
  <!-- the one call -->
  <g class="cd-instance">
    <rect x="250" y="190" width="220" height="140" rx="10"/>
  </g>
  <g class="cd-module">
    <rect x="266" y="200" width="188" height="26" rx="6"/>
    <text x="360" y="218">flux balance</text>
    <rect x="266" y="234" width="188" height="26" rx="6"/>
    <text x="360" y="252">flux variability</text>
    <rect x="266" y="268" width="188" height="26" rx="6"/>
    <text x="360" y="286">gene deletion</text>
    <rect x="266" y="302" width="188" height="26" rx="6"/>
    <text x="360" y="320">reaction deletion</text>
  </g>
  <text class="cd-note" x="360" y="346">one call, frog: one read of the document</text>
  <!-- the wires -->
  <line x1="196" y1="100" x2="554" y2="100" marker-end="url(#fr-arrow)"/>
  <path class="cd-wire" d="M 226 100 V 264 H 244" marker-end="url(#fr-arrow)"/>
  <circle cx="226" cy="100" r="3" fill="currentColor"/>
  <line x1="196" y1="164" x2="554" y2="164" marker-end="url(#fr-arrow)"/>
  <line class="cd-call" x1="458" y1="213" x2="554" y2="213" marker-end="url(#fr-arrow)"/>
  <line class="cd-call" x1="458" y1="247" x2="554" y2="247" marker-end="url(#fr-arrow)"/>
  <line class="cd-call" x1="458" y1="281" x2="554" y2="281" marker-end="url(#fr-arrow)"/>
  <line class="cd-call" x1="458" y1="315" x2="554" y2="315" marker-end="url(#fr-arrow)"/>
  <!-- the archive -->
  <g class="cd-instance">
    <rect x="520" y="16" width="304" height="324" rx="10"/>
  </g>
  <text class="cd-title" x="672" y="38">e_coli_core.omex</text>
  <g class="cd-artifact">
    <rect x="540" y="54" width="264" height="26" rx="4"/>
    <rect x="560" y="87" width="244" height="26" rx="4"/>
    <rect x="560" y="151" width="244" height="26" rx="4"/>
    <rect x="560" y="200" width="244" height="26" rx="4"/>
    <rect x="560" y="234" width="244" height="26" rx="4"/>
    <rect x="560" y="268" width="244" height="26" rx="4"/>
    <rect x="560" y="302" width="244" height="26" rx="4"/>
  </g>
  <text class="cd-mono cd-start" x="552" y="71">manifest.xml</text>
  <text class="cd-mono cd-start" x="572" y="104">e_coli_core.xml</text>
  <text class="cd-sub cd-start" x="728" y="104">the master</text>
  <text class="cd-mono cd-start" x="552" y="138">FROG/fbc-core/</text>
  <text class="cd-mono cd-start" x="572" y="168">metadata.json</text>
  <text class="cd-mono cd-start" x="572" y="217">01_objective.tsv</text>
  <text class="cd-mono cd-start" x="572" y="251">02_fva.tsv</text>
  <text class="cd-mono cd-start" x="572" y="285">03_gene_deletion.tsv</text>
  <text class="cd-mono cd-start" x="572" y="319">04_reaction_deletion.tsv</text>
</svg>

=== "Rust"

    ```rust
    let tables = fbc_core::frog(&text)?;
    let options = fbc_core::ReportOptions::default();
    let archive = fbc_core::archive("e_coli_core.xml", &text, &tables, &options)?;
    ```

=== "JavaScript"

    ```javascript
    const tables = await core.frog(modelText);
    const archive = await core.archive(modelText, tables, { filename: "e_coli_core.xml" });
    ```

=== "Python"

    ```python
    tables = fbc_core.frog(model_text)
    archive = fbc_core.archive(model_text, tables, filename="e_coli_core.xml")
    ```

=== "Command line"

    ```bash
    fbc-core archive e_coli_core.xml -o e_coli_core.omex
    ```

The archive's layout is decided in `fbc-core-omex` and nowhere else, so an archive from the
command line, from Python and from a page is the same archive. A reader finds a report by the
format each file is declared with in the manifest, never by its path, and the archive takes the
model's name and digests from the document it carries rather than from what a caller claims.

## The four tables

The column names are the ones the FROG specification fixes, not the engine's internal ones.

=== "objective"

    One row per objective: the optimum itself.

    | Column | What it holds |
    |---|---|
    | `model` | the model's identifier |
    | `objective` | the objective's `fbc:id` |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum |

=== "fva"

    One row per reaction: how far each flux can move while the objective is held at its
    optimum.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `reaction` | the reaction's identifier |
    | `flux` | the reference flux, from the objective's own solution |
    | `status` | `optimal` or `infeasible` |
    | `minimum`, `maximum` | the range the flux can take |
    | `fraction_optimum` | the fraction of the optimum the objective was held at |

=== "reaction_deletion"

    One row per reaction: the optimum with that one reaction knocked out.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `reaction` | the reaction deleted |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum without it |

=== "gene_deletion"

    One row per gene product: the optimum with that one gene knocked out, and with it every
    reaction whose gene association becomes false.

    | Column | What it holds |
    |---|---|
    | `model`, `objective` | as above |
    | `gene` | the gene product deleted |
    | `status` | `optimal` or `infeasible` |
    | `value` | the optimum without it |

## Why one call rather than four

Reading the document costs more than any single algorithm: **4.08 ms against 0.75 ms** for the
flux balance analysis itself, on `e_coli_core`. Every call hands the engine the document as
text, so a caller that runs four algorithms pays the reading four times.

`frog` is one call and pays it once, which is the usage that matters. A caller that wants
several analyses of one model would want a handle to a model already read, and the contract
deliberately has none: a handle is state, and state is how two runs stop agreeing.

## A genome scale model

`e_coli_core` is 95 reactions. A published genome scale reconstruction is an order of magnitude
larger, and a FROG report of one is where the cost actually lives: `iJR904`, at 1075 reactions
and 904 genes, is about four thousand solves of one linear program.

That report takes **two to three minutes** on a desktop with twenty hardware threads, in 67 MB
of memory, and it took **22 minutes** before the work described in
[reproducibility](reproducibility.md): the rows of the three per-reaction and per-gene tables
are solved at once on a native build, and presolve no longer re-runs on a solve that starts from
a basis. The run to run spread is wide, 145 s to 176 s across three runs of the same binary on
the same machine, because twenty workers competing for memory bandwidth is not a quiet
measurement. Treat it as a factor of eight, not as a number.

The browser keeps one worker, by choice: threads there would mean shared memory, a worker pool
and a bootstrap fetch, which trades the property the engine exists for against a speedup on a
machine that usually has one core to spare.

## The status of a row

`status` is `optimal` or `infeasible`, and it is the specification's **compound** rule rather
than a single solver status. A flux variability row is optimal when *either* direction solved,
because a bound that exists is a bound even if the other one does not. Both backends of
`fbc_curation` had this wrong
([fbc_curation#110](https://github.com/matthiaskoenig/fbc_curation/issues/110)).

An infeasible row carries no number: the value is absent rather than zero, because zero is a
flux a model can genuinely have.
