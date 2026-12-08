//! The python bindings of fbc-core.
//!
//! `run_json` is the whole algorithm contract of `fbc-core-abi`: text in, text out. Beside it
//! are the two archive calls, which answer in bytes because a COMBINE archive is a zip.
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

/// Builds a COMBINE archive from a description, and gives back its bytes.
///
/// The description is the JSON of `fbc_core_abi::archive::ArchiveSpec`. Where every file goes,
/// which entry is the master and what declares each one is the engine's decision, shared with
/// the command line and the browser, so a report written from Python is the same archive.
///
/// Raises `ValueError` with the engine's own words when the archive could not be built. Unlike
/// [`run_json`] this has an error channel, because a zip has no room to carry a message.
#[pyfunction]
fn write_archive(py: Python<'_>, spec_json: &str) -> PyResult<Vec<u8>> {
    py.detach(|| fbc_core_abi::archive::write(spec_json))
        .map_err(pyo3::exceptions::PyValueError::new_err)
}

/// Reads a COMBINE archive: the model it is about and every FROG report in it, as JSON.
///
/// What counts as a report is read from the manifest's format URIs, which is what the FROG
/// specification says, rather than from a filename a caller matched.
#[pyfunction]
fn read_archive(py: Python<'_>, archive: &[u8]) -> PyResult<String> {
    py.detach(|| fbc_core_abi::archive::read(archive))
        .map_err(pyo3::exceptions::PyValueError::new_err)
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("ABI_VERSION", fbc_core_abi::ABI_VERSION)?;
    // a FROG report names the solver and its version; both are fixed when this module is built
    m.add("SOLVER", env!("FBC_CORE_SOLVER"))?;
    m.add("SOLVER_VERSION", env!("FBC_CORE_SOLVER_VERSION"))?;
    m.add_function(wrap_pyfunction!(run_json, m)?)?;
    m.add_function(wrap_pyfunction!(write_archive, m)?)?;
    m.add_function(wrap_pyfunction!(read_archive, m)?)?;
    Ok(())
}
