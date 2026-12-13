//! The resolver against its shared cases (docs/spec/cases/resolve.json), and its reader against those of the protocol
//! (docs/spec/cases/plugin-ui-protocol.json).

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use spec_resolve::Surface;
use spec_resolve::protocol::{UiCaps, UiSurface, apply_ui_message};

const CASES: &str = include_str!("../../../docs/spec/cases/resolve.json");
const PROTOCOL: &str = include_str!("../../../docs/spec/cases/plugin-ui-protocol.json");
const PROTOCOL_VALUES: &str = include_str!("../../../docs/spec/plugin-ui.json");

/// counted gives {"@count": n} as an array of the texts 0 to n - 1.
fn counted(value: &Value) -> Value {
    match value {
        Value::Object(members) => match members.get("@count").and_then(Value::as_u64) {
            Some(count) => (0..count).map(|i| i.to_string()).collect(),
            None => members
                .iter()
                .map(|(name, value)| (name.clone(), counted(value)))
                .collect::<Map<_, _>>()
                .into(),
        },
        Value::Array(items) => items.iter().map(counted).collect(),
        other => other.clone(),
    }
}

/// same reports whether got holds want: an array by its elements, an object by the members that want names, an empty one as empty.
fn same(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::Array(got), Value::Array(want)) => {
            got.len() == want.len() && got.iter().zip(want).all(|(got, want)| same(got, want))
        }
        (Value::Object(got), Value::Object(want)) if want.is_empty() => got.is_empty(),
        (Value::Object(got), Value::Object(want)) => want.iter().all(|(name, want)| {
            // default: the answer leaves out a member that has nothing to tell.
            let nothing = match want {
                Value::Array(_) => json!([]),
                Value::Object(_) => json!({}),
                Value::String(_) => json!(""),
                _ => Value::Null,
            };
            let got = got.get(name).unwrap_or(&nothing);
            if name == "params" || name == "props" && want.get("text").is_some_and(Value::is_object)
            {
                spec_resolve::text::equal(got, want)
            } else {
                same(got, want)
            }
        }),
        (Value::Number(got), Value::Number(want)) => got.as_f64() == want.as_f64(),
        _ => got == want,
    }
}

/// Drawn is the tree that a host keeps from the answers.
#[derive(Default)]
struct Drawn {
    root: Vec<Value>,
    nodes: BTreeMap<String, Value>,
}

impl Drawn {
    fn take(&mut self, answer: &Value) {
        for path in answer["gone"].as_array().into_iter().flatten() {
            assert!(
                self.nodes.remove(path.as_str().unwrap()).is_some(),
                "{path} was not drawn"
            );
        }
        for node in answer["set"].as_array().into_iter().flatten() {
            self.nodes
                .insert(node["path"].as_str().unwrap().into(), node.clone());
        }
        if let Some(root) = answer["root"].as_array() {
            self.root.clone_from(root);
        }
    }

    fn tree(&self, paths: &[Value]) -> Value {
        paths
            .iter()
            .map(|path| {
                let mut node = self.nodes[path.as_str().unwrap()].clone();
                let children = node["children"].as_array().cloned().unwrap_or_default();
                node["children"] = self.tree(&children);
                if let Some(list) = node.get("list").cloned() {
                    node["props"]["length"] = list["length"].clone();
                    node["props"]["from"] = list["from"].clone();
                }
                node
            })
            .collect()
    }
}

fn texts(tree: &Value, into: &mut Vec<Value>) {
    for node in tree.as_array().unwrap() {
        if let Some(text) = node["props"].get("text") {
            into.push(text.clone());
        }
        texts(&node["children"], into);
    }
}

#[test]
fn the_resolver_gives_the_answers_of_each_case() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let values: Value = serde_json::from_str(PROTOCOL_VALUES).unwrap();
    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut caps = values["caps"].clone();
        let own = case["caps"].as_object().into_iter().flatten();
        for (cap, value) in values["treeCaps"].as_object().unwrap().iter().chain(own) {
            caps[cap] = value.clone();
        }
        let mount = json!({"surface": "s", "spec": case["spec"], "trees": case.get("trees").unwrap_or(&json!({})),
            "kinds": file["kinds"], "tokens": file["tokens"], "caps": caps});
        let mounted = Surface::mount_json(mount.to_string().as_bytes());
        let mut surface = match (mounted, case["error"].as_str()) {
            (Err(error), Some(want)) if error == want => continue,
            (Ok(surface), None) => surface,
            (mounted, want) => {
                failures.push(format!(
                    "{name}: mount gives {:?}, want {want:?}",
                    mounted.err()
                ));
                continue;
            }
        };
        let mut drawn = Drawn::default();
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let text = surface.update_json(counted(&step["do"]).to_string().as_bytes());
            let mut answer: Value = serde_json::from_str(&text).unwrap();
            drawn.take(&answer);
            let whole: Value =
                serde_json::from_str(&surface.update_json(b"[{\"do\":\"tree\"}]")).unwrap();
            let mut anew = Drawn::default();
            anew.take(&whole);
            assert_eq!(
                anew.nodes, drawn.nodes,
                "{name}, step {i}: the changes miss a node"
            );
            let tree = drawn.tree(&drawn.root);
            let mut shown = Vec::new();
            texts(&tree, &mut shown);
            answer["texts"] = shown.into();
            answer["tree"] = tree;
            let set = answer["set"].as_array().into_iter().flatten();
            answer["set"] = set.map(|node| node["path"].clone()).collect();
            for (member, want) in step.as_object().unwrap() {
                if member != "do" && !same(&answer, &json!({member: want})) {
                    failures.push(format!(
                        "{name}, step {i}: {member} = {}\n   want {want}",
                        answer[member.as_str()]
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn the_reader_gives_the_replies_of_the_protocol() {
    let file: Value = serde_json::from_str(PROTOCOL).unwrap();
    let mut caps = file["caps"].clone();
    caps["depth"] = 1.into();
    caps["steps"] = 1.into();
    let caps: UiCaps = serde_json::from_value(caps).unwrap();
    let mut count = 0;
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let before: UiSurface = serde_json::from_value(case["before"].clone()).unwrap();
        let mut surface = before.clone();
        let max_bytes = case["maxBytes"].as_u64().map(|bytes| bytes as usize);
        let command = case["command"].as_str().unwrap();
        match apply_ui_message(&mut surface, command, &case["params"], &caps, max_bytes) {
            Ok((reply, undo)) => {
                let got = json!({"outcome": reply.outcome, "current": reply.current});
                assert_eq!(got, case["reply"], "{name}");
                let after: UiSurface = serde_json::from_value(case["after"].clone()).unwrap();
                assert_eq!(surface, after, "{name}");
                undo.undo(&mut surface);
            }
            Err(refusal) => {
                let got = json!({"reason": refusal.reason, "text": refusal.text});
                assert_eq!(got, case["refusal"], "{name}");
            }
        }
        assert_eq!(surface, before, "{name}: undone");
        count += 1;
    }
    assert_eq!(count, 85);
}
