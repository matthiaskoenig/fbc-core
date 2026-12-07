//! The python bindings of fbc-core.
//!
//! One function, [`run_json`], which is the whole contract of `fbc-core-abi`: text in, text out.
//! Shaping it into keyword arguments and turning a refusal into an exception belong in
//! `python/fbc_core/__init__.py`, where a Python reader can read them.
//!
//! The analysis runs with the interpreter detached. A FROG report of a genome scale model takes
//! seconds, and nothing in it touches a Python object, so holding the GIL for that would stop
//! every other thread of the process for no reason.

use pyo3::prelude::*;

/// Runs one request against one document, and answers in the contract's JSON.
///
/// This raises nothing. Every failure is an `error` in the answer, which is what makes the call
/// safe across this boundary: a panic in an extension module aborts the interpreter, taking the
/// caller's whole session with it, so the contract is built to have none.
#[pyfunction]
fn run_json(py: Python<'_>, model_text: &str, request_json: &str) -> String {
    py.detach(|| fbc_core_abi::run_json(model_text, request_json))
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("ABI_VERSION", fbc_core_abi::ABI_VERSION)?;
    // a FROG report names the solver and its version; both are fixed when this module is built
    m.add("SOLVER", env!("FBC_CORE_SOLVER"))?;
    m.add("SOLVER_VERSION", env!("FBC_CORE_SOLVER_VERSION"))?;
    m.add_function(wrap_pyfunction!(run_json, m)?)?;
    Ok(())
}
