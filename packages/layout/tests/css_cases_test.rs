//! The native crate against the cases that Chrome measured and the inputs that it refuses (packages/layout/css/README.md, F2183). The
//! page and mygo run the same cases through the module of the same crate.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use soksak_layout::solve_json;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("css")
}

fn read(path: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
        .unwrap()
}

/// The differences of the answer to a case from the rects of Chrome, each number within a step of its grid, 1/64 px.
fn differences(case: &Value) -> Vec<String> {
    let input =
        json!({ "tree": case["tree"], "seat": case["seat"], "measure": case["measure"] });
    let answer: Value = serde_json::from_slice(&solve_json(input.to_string().as_bytes())).unwrap();
    if let Some(error) = answer.get("error") {
        return vec![format!("refused: {error}")];
    }
    let mut found = Vec::new();
    for (id, want) in case["rects"].as_object().unwrap() {
        let got = answer["rects"].get(id);
        match (want.as_object(), got) {
            (None, None) => {}
            (None, Some(_)) => found.push(format!("{id} has a rect and no box")),
            (Some(_), None) => found.push(format!("{id} has no rect")),
            (Some(want), Some(got)) => {
                for (key, value) in want {
                    let (value, got) = (value.as_f64().unwrap(), got[key].as_f64());
                    if !got.is_some_and(|got| (got - value).abs() <= 1. / 64.) {
                        found.push(format!("{id} {key} {got:?}, Chrome {value}"));
                    }
                }
            }
        }
    }
    found
}

#[test]
fn the_native_crate_gives_the_rects_of_chrome() {
    let mut files: Vec<_> = fs::read_dir(folder().join("cases"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    let mut failures = Vec::new();
    let mut count = 0;
    for file in files {
        for case in read(file)["cases"].as_array().unwrap() {
            count += 1;
            let found = differences(case);
            if !found.is_empty() {
                failures.push(format!("{}: {}", case["name"], found.join("; ")));
            }
        }
    }
    assert!(count > 0);
    assert!(
        failures.is_empty(),
        "{} of {count} cases fail\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_native_crate_refuses_each_refused_input_by_the_name_of_its_fault() {
    let file = read(folder().join("refused.json"));
    let mut failures = Vec::new();
    for each in file["refused"].as_array().unwrap() {
        let answer: Value =
            serde_json::from_slice(&solve_json(each["input"].as_str().unwrap().as_bytes()))
                .unwrap();
        match answer["error"].as_str() {
            None => failures.push(format!("{}: accepted", each["name"])),
            Some(error) => {
                for word in each["says"].as_array().unwrap() {
                    let word = word.as_str().unwrap();
                    if !error.contains(word) {
                        failures.push(format!("{}: {error:?} does not name {word}", each["name"]));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
