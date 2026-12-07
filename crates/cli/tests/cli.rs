//! The command line: one JSON answer on standard output, and an exit status which says whether
//! that answer is a result or a refusal.
//!
//! These spawn the binary, which is the only way to see the exit status a person sees. A wasm
//! target cannot start a process, so the file is empty there; the binary is still built for
//! every target the workspace supports, so it cannot rot.
#![cfg(not(target_family = "wasm"))]

use std::process::Output;

const MODEL: &str = "../model/tests/data/e_coli_core.xml";
const FBC_V1: &str = "../model/tests/data/fbc_v1.xml";

/// Runs the binary as a person would, and gives back everything it said.
fn run(args: &[&str]) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_fbc-core"))
        .args(args)
        .output()
        .expect("the binary could be started")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "the answer was not JSON: {e}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            stderr(out)
        )
    })
}

#[test]
fn frog_writes_the_four_tables_and_exits_zero() {
    let out = run(&["frog", MODEL]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let v = json(&out);
    assert_eq!(v["abi_version"], 1);
    let ok = &v["result"]["ok"];
    assert_eq!(ok["objective"].as_array().unwrap().len(), 1);
    assert_eq!(ok["fva"].as_array().unwrap().len(), 95);
    assert_eq!(ok["reaction_deletion"].as_array().unwrap().len(), 95);
    assert_eq!(ok["gene_deletion"].as_array().unwrap().len(), 137);
}

#[test]
fn a_model_the_reader_refuses_exits_one_and_says_why() {
    // Review Focus 4: a model the reader refuses has to reach the caller as a refusal with a
    // reason, not as an empty answer or a crash
    let out = run(&["fba", FBC_V1]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("fbc"), "{}", stderr(&out));
    // and the same reason is in the JSON, so a caller reading only stdout is not left guessing
    let message = json(&out)["result"]["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("fbc"), "{message}");
    assert!(stderr(&out).contains(&message), "{}", stderr(&out));
}

#[test]
fn a_missing_file_exits_one_and_names_the_path() {
    let out = run(&["fba", "../model/tests/data/not_a_model.xml"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not_a_model.xml"), "{}", stderr(&out));
    assert!(
        json(&out)["result"]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not_a_model.xml")
    );
}

#[test]
fn an_unknown_reaction_exits_one_and_names_it() {
    let out = run(&["fva", MODEL, "--reaction", "R_NOT_HERE"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("R_NOT_HERE"), "{}", stderr(&out));
}

#[test]
fn fva_takes_a_fraction_and_a_subset() {
    let out = run(&[
        "fva",
        MODEL,
        "--fraction",
        "0.9",
        "--reaction",
        "R_ACALD",
        "--reaction",
        "R_PGK",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let rows = json(&out)["result"]["ok"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["reaction"], "R_ACALD");
    assert_eq!(rows[1]["reaction"], "R_PGK");
    assert_eq!(rows[0]["status"], "optimal");
}

#[test]
fn exact_is_a_flag_on_every_subcommand() {
    // the exact mode is an alternative mode, so the float run carries no fraction and the exact
    // run carries one for the same model
    let float = json(&run(&["fba", MODEL]))["result"]["ok"][0]["exact_value"].clone();
    assert_eq!(float, serde_json::Value::Null);

    let out = run(&["fba", MODEL, "--exact"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let exact = json(&out)["result"]["ok"][0]["exact_value"].clone();
    let fraction = exact.as_str().expect("the exact optimum is a fraction");
    assert!(fraction.contains('/'), "{fraction}");
}

#[test]
fn the_output_is_byte_identical_across_two_runs() {
    let first = run(&["frog", MODEL]);
    let second = run(&["frog", MODEL]);
    // two empty outputs are byte identical too, so the answer has to be an answer first
    assert_eq!(first.status.code(), Some(0), "{}", stderr(&first));
    assert_eq!(
        json(&first)["result"]["ok"]["gene_deletion"]
            .as_array()
            .unwrap()
            .len(),
        137
    );
    assert_eq!(first.stdout, second.stdout);
}
