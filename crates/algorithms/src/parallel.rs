//! Running independent solves at once, where that is allowed.
//!
//! Every row of the flux variability table and of both deletion tables is a solve of the same
//! program with one thing changed and then put back. The rows do not see each other, so they
//! may be computed in any order, or at the same time. A FROG report of `iJR904` is about four
//! thousand such solves, which is the whole cost of a report.
//!
//! # Why this does not cost reproducibility
//!
//! The engine's promise is that a model gives the same numbers every time, on every platform.
//! Three things keep that true here, and all three are load-bearing:
//!
//! - **Each solve stays single threaded.** `fbc-core-lp` pins `threads(1)` and
//!   `concurrent(false)`, so no solve races methods against itself and no solve's answer depends
//!   on how fast a thread ran. What happens at once is whole solves, never the inside of one.
//! - **Each worker owns its program.** A worker clones the built program and changes only its
//!   own copy, so a solve sees exactly the program and the warm basis the serial version gave
//!   it - not one another row left half modified.
//! - **The rows come back in position order**, because `collect` on an indexed parallel iterator
//!   is ordered. The output is byte for byte what the serial loop produces, which is what
//!   `the_same_model_gives_the_same_report_every_time` asserts.
//!
//! # Why not in the browser
//!
//! The wasm module declares no imports at all: it cannot reach a thread any more than it can
//! reach a network, and the demo's test asserts that nothing is fetched. Threads in a browser
//! would mean shared memory, a worker pool and a bootstrap fetch, which would trade the
//! property the engine exists for against a speedup on a machine that has one core to spare.
//! So the parallel path is compiled only where threads are free: the `parallel` feature, which
//! is on by default, and never on `wasm32` whatever the feature says, so that
//! `--all-features` on a wasm target still builds the single threaded engine.

use fbc_core_lp::Lp;

/// Whether this build runs independent solves at once.
pub const PARALLEL: bool = cfg!(all(feature = "parallel", not(target_family = "wasm")));

/// Maps `row` over `items`, each call on its own copy of `lp`, in position order.
///
/// `lp` is the program as the caller prepared it: already built, already carrying its objective
/// row and its bounds. `row` may change the copy it is given however it likes.
#[cfg(all(feature = "parallel", not(target_family = "wasm")))]
pub(crate) fn map_rows<T, R>(
    lp: &mut Lp,
    items: &[T],
    row: impl Fn(&mut Lp, &T) -> R + Send + Sync,
) -> Vec<R>
where
    T: Send + Sync,
    R: Send,
{
    use rayon::prelude::*;

    // A copy of the program is the memory this costs, and on a model of a thousand reactions it
    // is not small, so the work is cut into exactly as many chunks as there are workers and no
    // more. `map_init` would be shorter, but its initialiser runs once per split rather than
    // once per worker, so the number of copies would be whatever rayon's splitting decided.
    //
    // The floor stops a handful of rows from being spread over twenty workers, where the copies
    // would cost more than the solves they save.
    const MIN_ROWS_PER_WORKER: usize = 8;

    let workers = rayon::current_num_threads().max(1);
    let chunk = items.len().div_ceil(workers).max(MIN_ROWS_PER_WORKER);

    // `par_chunks` is indexed and `flat_map_iter` keeps each chunk's rows in their own order, so
    // what comes back is position ordered: the serial loop's output, exactly.
    let template = &*lp;
    let row = &row;
    items
        .par_chunks(chunk)
        .flat_map_iter(move |chunk| {
            let mut lp = template.clone();
            chunk.iter().map(move |item| row(&mut lp, item))
        })
        .collect()
}

/// Maps `row` over `items` in order, on the one program it is given.
///
/// No copy is made: this is the path the wasm module takes, where a copy of the program would be
/// megabytes of a page's memory spent on nothing.
#[cfg(not(all(feature = "parallel", not(target_family = "wasm"))))]
pub(crate) fn map_rows<T, R>(lp: &mut Lp, items: &[T], row: impl Fn(&mut Lp, &T) -> R) -> Vec<R> {
    items.iter().map(|item| row(lp, item)).collect()
}
