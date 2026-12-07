//! The answer does not depend on how many workers computed it.
//!
//! Flux variability and the two deletion tables run their rows at once on a native build. That
//! is only allowed because a row sees nothing but the program it is handed, and because the rows
//! come back in position order however the work was cut up. Both of those are easy to break
//! later - a shared buffer, an unordered collect, a chunk size that drops a remainder - and
//! neither breaks loudly.
//!
//! So these tests compute the same tables under one worker and under many and demand byte
//! equality. One worker is the serial path in all but name, which is also the path the wasm
//! module takes, so this is the guard that the browser and the command line still agree.

use fbc_core_algorithms::{gene_deletion, reaction_deletion};
use fbc_core_model::FbcModel;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";

fn ecoli() -> FbcModel {
    let text = std::fs::read_to_string(MODEL).unwrap();
    FbcModel::from_sbml(&sbmlsim_sbml::read(&text).unwrap().model).unwrap()
}

/// Runs `f` on a pool of exactly `workers` threads.
#[cfg(all(feature = "parallel", not(target_family = "wasm")))]
fn with_workers<R: Send>(workers: usize, f: impl FnOnce() -> R + Send) -> R {
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap()
        .install(f)
}

/// Without the parallel path there is one worker whatever is asked for, which is the point.
#[cfg(not(all(feature = "parallel", not(target_family = "wasm"))))]
fn with_workers<R>(_workers: usize, f: impl FnOnce() -> R) -> R {
    f()
}

#[test]
fn flux_variability_does_not_depend_on_the_number_of_workers() {
    let m = ecoli();
    let all: Vec<usize> = (0..m.reactions.len()).collect();

    let one = with_workers(1, || fbc_core_algorithms::fva(&m, 0, 1.0, &all));
    let many = with_workers(7, || fbc_core_algorithms::fva(&m, 0, 1.0, &all));

    assert_eq!(one.len(), m.reactions.len());
    for (a, b) in one.iter().zip(many.iter()) {
        assert_eq!(
            a.reaction, b.reaction,
            "the rows came back in a different order"
        );
        assert_eq!(a.minimum.map(f64::to_bits), b.minimum.map(f64::to_bits));
        assert_eq!(a.maximum.map(f64::to_bits), b.maximum.map(f64::to_bits));
        assert_eq!(a.flux.map(f64::to_bits), b.flux.map(f64::to_bits));
        assert_eq!(a.status, b.status);
    }
}

#[test]
fn reaction_deletion_does_not_depend_on_the_number_of_workers() {
    let m = ecoli();
    let all: Vec<usize> = (0..m.reactions.len()).collect();

    let one = with_workers(1, || reaction_deletion(&m, 0, &all));
    let many = with_workers(7, || reaction_deletion(&m, 0, &all));

    assert_eq!(one.len(), m.reactions.len());
    for (a, b) in one.iter().zip(many.iter()) {
        assert_eq!(a.id, b.id, "the rows came back in a different order");
        assert_eq!(a.value.map(f64::to_bits), b.value.map(f64::to_bits));
        assert_eq!(a.status, b.status);
    }
}

#[test]
fn gene_deletion_does_not_depend_on_the_number_of_workers() {
    let m = ecoli();
    let all: Vec<usize> = (0..m.gene_products.len()).collect();

    let one = with_workers(1, || gene_deletion(&m, 0, &all));
    let many = with_workers(7, || gene_deletion(&m, 0, &all));

    assert_eq!(one.len(), m.gene_products.len());
    for (a, b) in one.iter().zip(many.iter()) {
        assert_eq!(a.id, b.id, "the rows came back in a different order");
        assert_eq!(a.value.map(f64::to_bits), b.value.map(f64::to_bits));
        assert_eq!(a.status, b.status);
    }
}

/// A table shorter than the per-worker floor must still come back whole, remainder included.
#[test]
fn a_table_smaller_than_one_chunk_still_comes_back_whole() {
    let m = ecoli();
    let three: Vec<usize> = vec![0, 1, 2];

    let rows = with_workers(7, || fbc_core_algorithms::fva(&m, 0, 1.0, &three));
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].reaction, m.reactions[0]);
    assert_eq!(rows[2].reaction, m.reactions[2]);
}
