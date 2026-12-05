//! Replays every case of the registry index member table (docs/spec/cases/registry-index-members.json) through
//! `sok registry use`.

use serde::Deserialize;
use serde_json::Value;

#[path = "support/folder.rs"]
mod folder;

use folder::Folder;

/// One case: the index that the file holds and the error of a refused index.
#[derive(Deserialize)]
struct MemberCase {
    id: String,
    index: Value,
    error: Option<String>,
}

/// The registry index member table of docs/spec/cases, which no package owns.
#[derive(Deserialize)]
struct MemberCases {
    cases: Vec<MemberCase>,
}

fn member_cases() -> MemberCases {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/registry-index-members.json"
    );
    let text = std::fs::read_to_string(path).expect("registry index member case table");
    let table: MemberCases =
        serde_json::from_str(&text).expect("registry index member case table JSON");
    assert!(
        !table.cases.is_empty(),
        "the registry index member case table holds no case"
    );
    table
}

// contract: install.registry.index-required-members
#[test]
fn registry_use_reads_the_registry_index_member_case_table() {
    let mut failures = vec![];
    for case in member_cases().cases {
        let folder = Folder::new("registry-index-members");
        let path = folder.path().join("index.json");
        std::fs::write(&path, case.index.to_string()).expect("write the index");
        let result = soksak_sok::plugins::use_registry(
            folder.path(),
            path.to_str().expect("UTF-8 path"),
            &soksak_sok::fetch::Fetcher::default(),
        );
        let written = folder.path().join("plugins/registry.json").exists();
        match (&case.error, result) {
            (None, Ok(_)) if written => {}
            (Some(want), Err(error))
                if error == format!("{}: {want}", path.display()) && !written => {}
            (want, got) => failures.push(format!(
                "case {}: {got:?}, plugins/registry.json written {written}, want error {want:?}",
                case.id
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
