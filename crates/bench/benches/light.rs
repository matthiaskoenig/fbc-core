//! The light benchmark: every algorithm, in milliseconds.
//!
//! It covers everything and runs light, so it belongs in the normal edit-and-check loop rather
//! than in an occasional session. The comparison is cobrapy with GLPK on the same work, warm:
//! 6.51 ms for the whole subset, measured on 2026-12-07.

use criterion::{Criterion, criterion_group, criterion_main};
use fbc_core_algorithms::{Mode, fba_all, fba_all_with, fva, gene_deletion, reaction_deletion};
use fbc_core_bench::{genes, model, reactions};

fn light(c: &mut Criterion) {
    let m = model();
    let o = m.active_objective;
    let rs = reactions(&m);
    let gs = genes(&m);

    c.bench_function("fba", |b| b.iter(|| fba_all(&m)));
    // the alternative mode, so what it costs is published rather than discovered
    c.bench_function("fba_exact", |b| b.iter(|| fba_all_with(&m, Mode::Exact)));
    c.bench_function("fva_10", |b| b.iter(|| fva(&m, o, 1.0, &rs)));
    c.bench_function("reaction_deletion_10", |b| {
        b.iter(|| reaction_deletion(&m, o, &rs))
    });
    c.bench_function("gene_deletion_9", |b| b.iter(|| gene_deletion(&m, o, &gs)));
    c.bench_function("light_subset", |b| {
        b.iter(|| {
            fba_all(&m);
            fva(&m, o, 1.0, &rs);
            reaction_deletion(&m, o, &rs);
            gene_deletion(&m, o, &gs);
        })
    });
}

criterion_group!(benches, light, parts);
criterion_main!(benches);

/// Where the time goes. The light subset calls four algorithms, and each builds its own linear
/// program, so the constraint matrix is assembled four times rather than once.
fn parts(c: &mut Criterion) {
    let m = model();
    // the page calls the engine with the document as text, so it pays this on every call: the
    // contract is stateless by design, and what that costs belongs beside the rest
    c.bench_function("sbml_read", |b| {
        let text = std::fs::read_to_string(fbc_core_bench::MODEL).unwrap();
        b.iter(|| sbmlsim_sbml::read(&text).unwrap())
    });
    c.bench_function("model_from_sbml", |b| {
        let text = std::fs::read_to_string(fbc_core_bench::MODEL).unwrap();
        let doc = sbmlsim_sbml::read(&text).unwrap();
        b.iter(|| fbc_core_model::FbcModel::from_sbml(&doc.model).unwrap())
    });
    c.bench_function("lp_new", |b| b.iter(|| fbc_core_lp::Lp::new(&m)));
}
