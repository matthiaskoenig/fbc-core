# Reproducibility

A witness which gives a different answer on the second run is not a witness. Everything below
is measured rather than asserted, and the tests that measure it run on every commit.

## Each platform repeats itself exactly

One algorithm, one thread, no concurrent racing of methods, and the same solver settings in
`wasm32` as natively. A test runs a model ten times and asserts the output is identical. Two
native runs are byte for byte the same, and so are two runs in a page.

There is deliberately **no flag that changes the solver's settings**. A caller who could change
them could produce a report that does not reproduce, which is the thing this engine exists to
prevent.

## The exact rational mode

`mode="exact"` solves the same program in exact rational arithmetic instead of floating point.
It is an alternative a caller asks for, never the default, because the float mode is what FROG
reports today and what the comparison against cobrapy is against.

What it buys is that every number is the correctly rounded value of the optimum the solver
reached, rather than the endpoint of a float simplex.

**It costs 1.57x the float mode** - 1.29 ms against 822 µs for a flux balance analysis, measured
in one run so the ratio is comparable - not the orders of magnitude rational arithmetic usually
implies. `feasible` solves in floating point and then repairs and certifies the result in
rationals, so the exact mode pays for the certification, not for a rational simplex. A whole
four-table FROG report of `e_coli_core` is exact in **0.11 s**.

That last figure was 0.69 s until the exact path was given the basis of its own first solve to
start from. Every solve of a report is the same program with one coefficient changed, so the
previous solve's basis is nearly the answer; starting cold instead was costing six sevenths of
the run. The numbers it reports did not move, because a starting basis changes where the solver
begins and not where it arrives.

The tables keep exactly the shape the float mode gives them. The rational itself is reported in
one added field, `exact_value`, as a `"numerator/denominator"` string.

!!! warning "Exact does not mean two builds agree bit for bit"

    It makes each number the correctly rounded optimum, which is a different guarantee. It
    measurably does not close the gap between builds - see below, where the exact mode differs
    in *more* places than the float mode.

## How far the browser and the command line agree

The whole point rests on the browser being the same witness as the command line, so this is
measured. `js/test/parity.test.mjs` runs a complete FROG report of `e_coli_core` through the
module a page loads and through the native binary, and compares all **609 numbers** of the four
tables, in both modes.

| Comparison | Result |
|---|---|
| the growth rate, both modes | **bit for bit identical** - the test allows no difference at all |
| native against `wasm32-wasip1` | **bit for bit identical** across the whole report |
| native against `wasm32-unknown-unknown`, float | 12 of 609 numbers differ |
| native against `wasm32-unknown-unknown`, exact | 25 of 609 numbers differ |

Every difference is a flux variability bound or flux, each by one or two units in the last
place: about 2e-16 relative, a hundred million times inside the 1e-6 a FROG report is compared
at. No curation verdict can turn on it.

**Why the two wasm builds differ is an open question**, not a settled one. The test holds the
gap to 1e-12, so a widening would fail CI rather than pass unnoticed.

## Three places it agrees with cobrapy on purpose

The comparison against cobrapy is what this engine is for, so where cobrapy and a literal
reading of the specification differ, the tests pin cobrapy and say so.

- **A reaction named twice in one objective keeps the last coefficient** rather than having its
  coefficients summed. Two `fluxObjective` elements naming one reaction is legal SBML and
  libsbml reports no error; summing them, which the specification's semantics would give, would
  double the objective.
- **`fraction_of_optimum` multiplies the optimum as a signed number.** It is only a relaxation
  when the optimum has the sign the sense implies, so a maximised objective whose optimum is
  negative gets a *tighter* constraint from a fraction below one. FROG itself always asks
  for 1.0.
- **A gene product resolves by its `fbc:id` or by its `fbc:label`.** The two differ in practice,
  `G_b0008` against `b0008`, and cobrapy reports the label where the document says the
  identifier. A caller passing the wrong one would otherwise knock out nothing and see every
  gene deletion come back as the wild type.

## Two bugs of fbc_curation that cannot recur here

- **A gene in no association is not a lethal deletion**
  ([fbc_curation#108](https://github.com/matthiaskoenig/fbc_curation/issues/108)). Its row
  carries the wild type's value, because deleting it knocks out no reaction.
- **A flux variability row is optimal when either direction solved**
  ([fbc_curation#110](https://github.com/matthiaskoenig/fbc_curation/issues/110)), which is the
  specification's compound termination rule. Both backends of `fbc_curation` had this wrong.
