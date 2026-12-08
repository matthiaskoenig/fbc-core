//! The version of the solver compiled into this program, read at build time.
//!
//! A FROG report names the solver which produced it and that solver's version. `feasible` is
//! not a package the caller installed and can swap - it is linked into this binary - so nothing
//! at run time can be asked what version it is, and the metadata of a report cannot leave the
//! field out: it is required to be present.
//!
//! The version therefore comes from the workspace's `Cargo.lock`, which is the resolved
//! version rather than the requirement in the manifest, and which is present both in a
//! workspace build and in the sdist. A published crate has no workspace lock beside it, and a
//! report then names the solver without claiming a version for it, which is what the build
//! warns about rather than failing over.

use std::path::Path;

const SOLVER: &str = "feasible";

fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let lock = Path::new(&root).join("../../Cargo.lock");
    println!("cargo::rerun-if-changed={}", lock.display());
    let version = locked_version(&lock).unwrap_or_else(|| {
        // not an error: a build from a tree without the lock still has to produce a program,
        // and a report then names the solver without claiming a version for it
        println!(
            "cargo::warning=no version for {SOLVER} in {}",
            lock.display()
        );
        "unknown".to_string()
    });
    println!("cargo::rustc-env=FBC_CORE_SOLVER={SOLVER}");
    println!("cargo::rustc-env=FBC_CORE_SOLVER_VERSION={version}");
}

/// The version `Cargo.lock` resolved the solver to.
fn locked_version(lock: &Path) -> Option<String> {
    let text = std::fs::read_to_string(lock).ok()?;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim() != format!("name = \"{SOLVER}\"") {
            continue;
        }
        // the version follows the name inside the same [[package]] block
        for next in lines.by_ref() {
            if let Some(rest) = next.trim().strip_prefix("version = \"") {
                return Some(rest.trim_end_matches('"').to_string());
            }
            if next.trim().starts_with("[[") {
                break;
            }
        }
    }
    None
}
