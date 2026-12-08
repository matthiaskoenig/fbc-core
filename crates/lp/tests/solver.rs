//! The solver's version the engine reports is the one it is built with.
//!
//! Native only: these read the workspace's own manifest and lock file, which sit above the two
//! directories the wasm test runner opens, and what they check does not depend on the target.
#![cfg(not(target_os = "wasi"))]

use fbc_core_lp::{SOLVER, SOLVER_VERSION};

/// The version `Cargo.lock` resolved the solver to.
fn locked() -> String {
    let lock = std::fs::read_to_string("../../Cargo.lock").expect("the workspace lock file");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{SOLVER}\"") {
            let version = lines.next().expect("a version line after the name");
            return version
                .trim()
                .trim_start_matches("version = ")
                .trim_matches('"')
                .to_string();
        }
    }
    panic!("{SOLVER} is not in Cargo.lock");
}

#[test]
fn the_reported_version_is_the_locked_one() {
    assert_eq!(SOLVER_VERSION, locked());
}

#[test]
fn the_workspace_pins_the_reported_version_exactly() {
    let manifest = std::fs::read_to_string("../../Cargo.toml").expect("the workspace manifest");
    let pin = format!("{SOLVER} = {{ version = \"={SOLVER_VERSION}\"");
    assert!(
        manifest.lines().any(|line| line.starts_with(&pin)),
        "the workspace manifest does not pin {SOLVER} to exactly {SOLVER_VERSION}"
    );
}
