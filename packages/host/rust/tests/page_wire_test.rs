//! The producer of the page-wire cases (docs/spec/cases/page-wire/README.md). Each case with replay true runs against the host:
//! each call of the case goes through the operation that the host method of the call runs, and each reply is compared with the
//! reply of the case. A call of the page is named as the page names it. The same cases run in the Go host.

use soksak_host_test_support::folder;
use soksak_host_test_support::wire_replay;

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value, json};
use soksak_host::event_log::EventLog;
use soksak_host::event_relay::log_command;
use soksak_host::workspace::Workspace;
use wire_replay::{CaseWriter, difference, examples};

/// The folder of the cases, relative to the package of the host library.
const CASES: &str = "../../../docs/spec/cases/page-wire";

/// A project of the registry: its root names a string variable whose folder the producer creates, and each file is written there.
#[derive(Deserialize)]
struct Project {
    id: String,
    root: String,
    #[serde(default)]
    files: Map<String, Value>,
}

/// One case file. Its members are the members of the README table; an unknown member is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    #[allow(dead_code)]
    description: String,
    replay: Option<bool>,
    reason: Option<String>,
    /// `true` when the case needs a window; a producer without windows skips it and names `window` as its reason.
    window: Option<bool>,
    /// The calls that the page-wire reader answers without a step; this producer runs no page, so it only checks the names.
    filter: Option<Vec<String>>,
    writer: Option<Writer>,
    #[serde(default)]
    variables: Map<String, Value>,
    /// The projects of the registry that the producer registers before the steps (docs/spec/cases/page-wire/README.md#members).
    #[serde(default)]
    projects: Vec<Project>,
    /// The stored documents and the page actions of a window run (docs/spec/cases/page-wire/README.md#members); this producer runs no
    /// window, so it reads them only as members of the case.
    #[allow(dead_code)]
    workspace: Option<Value>,
    #[allow(dead_code)]
    commands: Option<Value>,
    /// The name of a start case of the folder, whose steps play before the steps of this case (docs/spec/cases/page-wire/README.md#members).
    start: Option<String>,
    steps: Vec<Step>,
}

/// Composes a case with its start member: the steps of the start case play first, and its variables and filter apply to the case, which
/// keeps its own variables and filter where it has them. The refusal texts are those of the page-wire reader (test/runtime/page-wire.js).
fn compose_start(own: Case, directory: &Path) -> Result<Case, String> {
    let Some(start_name) = own.start.clone() else {
        return Ok(own);
    };
    if start_name.is_empty() {
        return Err(format!("{}: start must name a start case", own.name));
    }
    let file = directory.join(format!("{start_name}.json"));
    let data = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    let start: Case =
        serde_json::from_slice(&data).map_err(|error| format!("{}: {error}", file.display()))?;
    if start.start.is_some() {
        return Err(format!(
            "{}: the start case {start_name} names a start case of its own",
            own.name
        ));
    }
    // A case holds no start steps of its own: its first steps must not repeat the steps of the start case.
    if !start.steps.is_empty() && own.steps.len() >= start.steps.len() {
        let repeats = own.steps[..start.steps.len()]
            .iter()
            .zip(&start.steps)
            .all(|(own_step, start_step)| step_value(own_step) == step_value(start_step));
        if repeats {
            return Err(format!(
                "{}: the case copies the steps of its start case {start_name}, which the start member plays",
                own.name
            ));
        }
    }
    let mut variables = start.variables.clone();
    variables.extend(own.variables.clone());
    let mut steps = start.steps;
    steps.extend(own.steps);
    Ok(Case {
        name: own.name,
        description: own.description,
        replay: own.replay,
        reason: own.reason,
        // The steps of the start case play in the case, so a case whose start case needs a window needs a window.
        window: if start.window == Some(true) {
            start.window
        } else {
            own.window
        },
        filter: own.filter.or(start.filter),
        writer: own.writer,
        variables,
        projects: own.projects,
        workspace: own.workspace,
        commands: own.commands,
        start: own.start,
        steps,
    })
}

/// The JSON value of a step, which two steps are equal by.
fn step_value(step: &Step) -> Value {
    json!({
        "call": step.call.as_ref().map(|call| json!({"name": call.name, "payload": call.payload, "cids": call.cids})),
        "reply": step.reply.as_ref().map(|reply| json!({"result": reply.result, "error": reply.error, "held": reply.held})),
        "notice": step.notice,
        "listen": step.listen,
        "change": step.change,
        "close": step.close,
    })
}

/// The state of the event writer of the host that the case runs against. Without the member, the writer has no policy file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Writer {
    policy: bool,
}

/// One call step, one reply step, one notice step, one listen step, one change step or one close step.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    call: Option<Call>,
    reply: Option<Reply>,
    notice: Option<Value>,
    listen: Option<Value>,
    change: Option<Value>,
    close: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    name: String,
    payload: Option<Value>,
    #[allow(dead_code)]
    cids: Option<Vec<String>>,
}

/// The result, which is null when the host answers nothing, or the error text. `held` belongs to the reader; the producer compares
/// the reply as any other.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    #[serde(default, deserialize_with = "present")]
    result: Option<Value>,
    error: Option<String>,
    #[allow(dead_code)]
    held: Option<bool>,
}

/// Keeps a `null` result as `Some(Null)`, so a reply that records `null` differs from a reply that records nothing.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// Runs one call of the page. The page names the call as the runtime names it.
fn invoke(
    writer: &EventLog,
    workspace: &Workspace,
    name: &str,
    payload: Option<Value>,
) -> Result<Value, String> {
    let Some(payload) = payload else {
        return Err(format!(
            "call {name} has 0 arguments, the case records one payload"
        ));
    };
    match name {
        // The tauriv2 command `log`: the lines go to the transcript of the window, and the reply is the classes of a policy-read,
        // the clocks of a clock request, or nothing.
        "log" => {
            let reply = log_command(writer, payload)?;
            if let Some(classes) = reply.classes {
                return Ok(json!({ "classes": classes }));
            }
            serde_json::to_value(reply.clock).map_err(|error| error.to_string())
        }
        // `workspace::handle` runs the request in the store, and a snapshot carries the identifiers of the open windows, which
        // are none in this run.
        "workspace" => {
            let snapshot = payload["kind"] == "snapshot";
            let request: soksak_host::workspace::Request =
                serde_json::from_value(payload).map_err(|error| error.to_string())?;
            let mut result = workspace.apply(request)?;
            if snapshot {
                result["open"] = json!([]);
            }
            Ok(result)
        }
        other => Err(format!(
            "the case calls {other}, which the producer does not run"
        )),
    }
}

/// Registers the projects of the case through the workspace request add, with the folder that the producer creates for each root and the
/// identity that the platform gives the folder. The folders are returned so that they stay until the run ends.
fn register_projects(case: &Case, workspace: &Workspace) -> Result<Vec<folder::Folder>, String> {
    let mut folders = Vec::new();
    for project in &case.projects {
        let declared = project
            .root
            .strip_prefix('$')
            .and_then(|name| case.variables.get(name))
            .and_then(|spec| spec.get("type"))
            .and_then(|ty| ty.as_str());
        if declared != Some("string") {
            return Err(format!(
                "project {}: root {:?} must name a string variable",
                project.id, project.root
            ));
        }
        let directory = folder::Folder::new();
        for (file, content) in &project.files {
            if !Path::new(file)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
            {
                return Err(format!(
                    "project {}: file {file:?} leaves the root",
                    project.id
                ));
            }
            let path = directory.path().join(file);
            let parent = path.parent().unwrap_or(directory.path());
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            fs::write(&path, content.to_string()).map_err(|error| error.to_string())?;
        }
        let root = directory
            .path()
            .to_str()
            .ok_or("project folder is not UTF-8")?;
        let resolved = soksak_host::projects::folder(root, directory.path())?;
        let request = json!({
            "kind": "add",
            "project": { "id": project.id, "root": resolved.root, "identity": resolved.identity },
        });
        workspace.apply(serde_json::from_value(request).map_err(|error| error.to_string())?)?;
        folders.push(directory);
    }
    Ok(folders)
}

fn run_case(name: &str, file: &Path) -> Result<(), String> {
    let data = fs::read(file).map_err(|error| error.to_string())?;
    let case: Case =
        serde_json::from_slice(&data).map_err(|error| format!("{}: {error}", file.display()))?;
    if case.name != name {
        return Err(format!("name {:?} does not match the file name", case.name));
    }
    let case = compose_start(case, file.parent().unwrap_or(Path::new(".")))?;
    // A filtered call is answered by the reader and is not a step of the case, so the producer refuses a name that the reader does
    // not answer (docs/spec/cases/page-wire/README.md#members).
    for call_name in case.filter.iter().flatten() {
        if !matches!(
            call_name.as_str(),
            "notificationState" | "setTheme" | "setMenuLanguage"
        ) {
            return Err(format!(
                "filter names {call_name}, which the reader does not answer"
            ));
        }
    }
    match case.replay {
        None => return Err("replay is missing".into()),
        Some(false) => {
            return match case.reason.as_deref() {
                Some(reason) if !reason.is_empty() => Ok(()),
                _ => Err("a case with replay false must give its reason".into()),
            };
        }
        Some(true) => {}
    }
    // A case that needs a window is skipped by a producer without windows, and its reason names the member.
    if case.window == Some(true) {
        return Ok(());
    }
    // The producer runs the calls of the host without a window, and a notice reaches only the listeners of a window; the
    // registration of a listener is made by a page, which this producer does not have.
    for (index, step) in case.steps.iter().enumerate() {
        if step.notice.is_some() {
            return Err(format!(
                "step {index} is a notice, which this producer cannot observe; the case needs replay false and the reason"
            ));
        }
        if step.listen.is_some() {
            return Err(format!(
                "step {index} is the registration of a listener, which this producer has no page to make; the case needs replay false and the reason"
            ));
        }
        if step.change.is_some() || step.close.is_some() {
            return Err(format!(
                "step {index} is a change or the close of a window, which this producer has no window for; the case needs replay false and the reason"
            ));
        }
    }
    if !case.steps.len().is_multiple_of(2) {
        return Err("the steps are not call and reply pairs".into());
    }
    // A case with no steps sends no call, so the producer has no call to run and the case passes with nothing to compare.
    let writer = CaseWriter::start(case.writer.as_ref().is_some_and(|writer| writer.policy));
    let configuration = folder::Folder::new();
    let workspace = Workspace::new(configuration.path().into());
    let _project_folders = register_projects(&case, &workspace)?;
    for (index, pair) in case.steps.chunks(2).enumerate() {
        let (Some(call), Some(reply)) = (&pair[0].call, &pair[1].reply) else {
            return Err(format!(
                "step {}: a call step must be followed by its reply step",
                index * 2
            ));
        };
        let payload = call
            .payload
            .as_ref()
            .map(|payload| examples(payload, &case.variables))
            .transpose()
            .map_err(|error| format!("step {}: {error}", index * 2))?;
        let result = invoke(&writer.log, &workspace, &call.name, payload);
        let step = index * 2;
        if let Some(error) = &reply.error {
            match result {
                Err(actual) if &actual == error => continue,
                other => {
                    return Err(format!(
                        "step {step}: {} returned {other:?}, the case records the error {error:?}",
                        call.name
                    ));
                }
            }
        }
        let value = result.map_err(|error| {
            format!(
                "step {step}: {} returned the error {error}, the case records the result {:?}",
                call.name, reply.result
            )
        })?;
        let want = reply.result.clone().unwrap_or(Value::Null);
        if let Some(found) = difference("reply", &want, &value, &case.variables) {
            return Err(format!("step {step}: {}: {found}", call.name));
        }
    }
    Ok(())
}

/// Runs each page-wire case of the folder with replay true, one after the other: the records of the host are process-wide.
// contract: page.wire.replays-recorded-cases
#[test]
fn every_page_wire_case_with_replay_true_gives_its_recorded_reply() {
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(CASES)
        .unwrap_or_else(|error| panic!("{CASES}: {error}"))
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| {
            let name = path
                .file_name()?
                .to_str()?
                .strip_suffix(".json")?
                .to_string();
            path.is_file().then_some((name, path))
        })
        .collect();
    names.sort();
    assert!(!names.is_empty(), "{CASES} holds no case");
    let mut failures = Vec::new();
    for (name, file) in &names {
        match run_case(name, file) {
            Ok(()) => println!("passed {name}"),
            Err(error) => {
                println!("failed {name}: {error}");
                failures.push(format!("{name}: {error}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        names.len(),
        failures.join("\n")
    );
}
