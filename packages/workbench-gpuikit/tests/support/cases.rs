//! The case loader of the Rust tests: it reads a shared case file of `docs/spec/cases`, returns every case of each case
//! list of the file, and refuses a member that the reader of the file does not know
//! ([workbench conformance](../../../../docs/spec/host-parity.md#workbench-conformance), rule 3).

// Each test binary that includes the loader uses a part of it.
#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::{Map, Value};

/// One case of a case list: the list that holds it, its name and its members.
pub struct Case {
    pub list: String,
    pub name: String,
    pub fields: Map<String, Value>,
}

/// A case file: the members that every case of the file reads, and its cases in the order of the file.
pub struct CaseFile {
    pub shared: Map<String, Value>,
    pub cases: Vec<Case>,
}

/// A case list of a file and the members that its reader knows.
pub struct List<'a> {
    pub name: &'a str,
    pub fields: &'a [&'a str],
}

/// The folder of the shared case files.
pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/cases")
}

/// Reads the case file `path` of the folder, whose case lists are `lists` and whose other members are `shared`.
/// A member of the file or of a case that the reader does not know fails with the file and the member.
pub fn load(path: &str, lists: &[List], shared: &[&str]) -> Result<CaseFile, String> {
    let file = folder().join(path);
    let text = std::fs::read_to_string(&file).map_err(|error| format!("{path}: {error}"))?;
    let document: Value =
        serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    let Value::Object(document) = document else {
        return Err(format!("{path}: the case file is not an object"));
    };
    let mut result = CaseFile {
        shared: Map::new(),
        cases: Vec::new(),
    };
    for (key, value) in document {
        if key == "description" {
            continue;
        }
        if shared.contains(&key.as_str()) {
            result.shared.insert(key, value);
            continue;
        }
        let Some(list) = lists.iter().find(|list| list.name == key) else {
            return Err(format!("{path}: unknown member {key}"));
        };
        let Value::Array(items) = value else {
            return Err(format!("{path}: {key} is not a list of cases"));
        };
        for item in items {
            let Value::Object(fields) = item else {
                return Err(format!("{path}: a case of {key} is not an object"));
            };
            let Some(Value::String(name)) = fields.get("name") else {
                return Err(format!("{path}: a case of {key} has no name"));
            };
            let name = name.clone();
            if let Some(unknown) = fields
                .keys()
                .find(|field| *field != "name" && !list.fields.contains(&field.as_str()))
            {
                return Err(format!(
                    "{path}: case {name} of {key} has the unknown member {unknown}"
                ));
            }
            result.cases.push(Case {
                list: key.clone(),
                name,
                fields,
            });
        }
    }
    Ok(result)
}
