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
fn an_fbc_version_1_model_exits_one_and_says_why() {
    // Review Focus 4: a model the engine refuses has to reach the caller as a refusal with a
    // reason, not as an empty answer or a crash
    let out = run(&["fba", FBC_V1]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("fbc version 1"), "{}", stderr(&out));
    // and the same reason is in the JSON, so a caller reading only stdout is not left guessing
    let message = json(&out)["result"]["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("fbc version 1"), "{message}");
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

    // and it really is on EVERY subcommand, which the name of this test claims and only the
    // flux balance analysis used to show: a flag clap accepts but never passes on would look
    // exactly like one that works
    for (args, field) in [
        (vec!["fva", MODEL, "--reaction", "R_PGI"], "flux"),
        (
            vec!["reaction-deletion", MODEL, "--reaction", "R_PGI"],
            "value",
        ),
        (vec!["gene-deletion", MODEL, "--gene", "G_b2276"], "value"),
        (vec!["frog", MODEL], "objective"),
    ] {
        let mut exact_args = args.clone();
        exact_args.push("--exact");
        let out = run(&exact_args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{:?}: {}",
            exact_args,
            stderr(&out)
        );
        // the exact mode reaches the engine rather than being accepted and dropped: it is
        // slower by construction, so the numbers are what has to show it, and the objective of
        // the exact run is the one number every one of these tables carries
        // each table carries the optimum under its own name: a deletion row calls it `value`,
        // a flux variability row calls the reference flux `flux`, and a FROG report keeps it in
        // the objective table
        let value = |o: &std::process::Output| {
            let v = json(o);
            let r = &v["result"]["ok"];
            let picked = if field == "objective" {
                r["objective"][0]["value"].clone()
            } else {
                r[0][field].clone()
            };
            picked
                .as_f64()
                .unwrap_or_else(|| panic!("no {field} in the answer: {picked}"))
        };
        let float = value(&run(&args));
        let got = value(&out);
        // close, not equal: the exact mode reports the correctly rounded optimum where the
        // float mode reports the endpoint of a float simplex, so the two differ in the last
        // place or two. That difference is the whole point of the mode, and it is also the
        // evidence that the flag reached the engine rather than being accepted and dropped.
        assert!(
            (got - float).abs() < 1e-9,
            "{exact_args:?}: exact {got} against float {float}"
        );
    }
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

#[test]
fn a_reader_that_stops_early_is_not_a_panic() {
    // The FROG report is about a megabyte of JSON, so reading it with `head`, or in `less` and
    // quitting, is the ordinary way to look at it. Rust ignores SIGPIPE, so the write fails with
    // EPIPE and an unguarded `println!` panics: the person gets a panic trace and exit 101,
    // which is neither of the two statuses this program's contract defines.
    use std::io::Read;
    use std::process::Stdio;

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_fbc-core"))
        .args(["frog", MODEL])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary could be started");
    let mut out = child.stdout.take().expect("stdout is piped");
    let mut first = [0u8; 64];
    out.read_exact(&mut first).expect("the answer started");
    // the reader stops here, as `head` does
    drop(out);
    let status = child.wait().expect("it finished");
    assert_ne!(status.code(), Some(101), "it panicked on the broken pipe");
    assert!(
        matches!(status.code(), Some(0) | Some(1)),
        "the exit status is {status:?}, and the contract defines only 0 and 1"
    );
}

#[test]
fn a_fraction_that_is_not_a_fraction_names_the_flag_and_the_value() {
    // a fraction of the optimum outside [0, 1] is not a relaxation: a negative one widens the
    // table instead of narrowing it, and the person gets a flux variability table which looks
    // exactly like a correct one and is ten times too wide
    // `--fraction=-5` rather than `--fraction -5`: clap reads a bare `-5` as a flag and refuses
    // the command line itself, which is its job and not this program's
    for bad in ["-5", "2", "nan", "inf"] {
        let flag = format!("--fraction={bad}");
        let out = run(&["fva", MODEL, &flag, "--reaction", "R_PGI"]);
        assert_eq!(out.status.code(), Some(1), "--fraction {bad} was accepted");
        let said = stderr(&out).to_lowercase();
        assert!(said.contains("fraction"), "{bad}: {said}");
        assert!(said.contains(bad), "{bad}: {said}");
    }
}

#[test]
fn a_fraction_inside_zero_to_one_is_accepted() {
    for good in ["0", "0.5", "1"] {
        let flag = format!("--fraction={good}");
        let out = run(&["fva", MODEL, &flag, "--reaction", "R_PGI"]);
        assert_eq!(out.status.code(), Some(0), "{good}: {}", stderr(&out));
    }
}
