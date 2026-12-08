//! The process sidecar of the process identity tests (tests/process_identity_test.rs), a program on every system. Without the
//! variable SOKSAK_TEST_PROCESS_CHILD it is the sidecar: a body {"start": "surface"} starts a root process for the surface whose
//! child sleeps and answers {"root", "child"}; {"start": "helper"} starts a sleeper for no surface and answers {"helper"}; a
//! process query is answered from the processes that it started, which it records before it answers the line that started them.
//! The variable makes it a process that the sidecar starts: "root" starts a "sleeper", writes its process identifier on a line
//! and waits for it, and "sleeper" sleeps. The Go tests run their test binary in the same roles (process_identity_test.go).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

use serde_json::{Value, json};

/// The variable that names the role of a process that the sidecar starts.
const PROCESS_CHILD: &str = "SOKSAK_TEST_PROCESS_CHILD";

/// The start time of `pid` in milliseconds since the Unix epoch, as the host reads it from the process table
/// (docs/spec/sidecars.md#process-identity).
fn started(pid: u32) -> i64 {
    soksak_host::platform::current()
        .and_then(|platform| platform.process_entry(pid))
        .unwrap()
        .unwrap_or_else(|| panic!("process {pid} is not in the process table"))
        .started
}

/// A process of this program in `role`.
fn child(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.env(PROCESS_CHILD, role);
    command
}

/// Ends `child` and waits for it; the end of a sleeper that the sidecar started is not a failure.
fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn root() {
    let mut sleeper = child("sleeper").spawn().unwrap();
    println!("{}", sleeper.id());
    std::io::stdout().flush().unwrap();
    sleeper.wait().unwrap();
}

fn sidecar() {
    let mut output = std::io::stdout().lock();
    let mut write = |value: Value| {
        let mut line = serde_json::to_vec(&value).unwrap();
        line.push(b'\n');
        output.write_all(&line).unwrap();
        output.flush().unwrap();
    };
    let mut records: HashMap<u32, (Option<String>, i64)> = HashMap::new();
    let mut children = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if let Some(process) = line.get("process").and_then(Value::as_u64) {
            let request = &line["request"];
            match records.get(&(process as u32)) {
                Some((Some(surface), at)) => write(
                    json!({"process": process, "request": request, "surface": surface, "started": at}),
                ),
                _ => write(json!({"process": process, "request": request, "surface": null})),
            }
            continue;
        }
        let surface = line["surface"].as_str().unwrap().to_string();
        if line.get("closed").is_some() {
            write(json!({"surface": surface, "closed": true}));
            continue;
        }
        match line["body"]["start"].as_str() {
            Some("surface") => {
                let mut root = child("root").stdout(Stdio::piped()).spawn().unwrap();
                let pid = root.id();
                records.insert(pid, (Some(surface.clone()), started(pid)));
                let mut first = String::new();
                BufReader::new(root.stdout.take().unwrap())
                    .read_line(&mut first)
                    .unwrap();
                let sleeper: u32 = first.trim().parse().unwrap();
                children.push(root);
                write(json!({"surface": surface, "body": {"root": pid, "child": sleeper}}));
            }
            Some("helper") => {
                let helper = child("sleeper").spawn().unwrap();
                records.insert(helper.id(), (None, started(helper.id())));
                write(json!({"surface": surface, "body": {"helper": helper.id()}}));
                children.push(helper);
            }
            other => panic!("unknown start {other:?}"),
        }
    }
    for child in children {
        end(child);
    }
}

fn main() {
    match std::env::var(PROCESS_CHILD).as_deref() {
        Ok("root") => root(),
        // timer clock sleeper end: the sleeper is a process that runs until its parent or the test ends it, so no event of its own
        // ends it.
        Ok("sleeper") => std::thread::sleep(std::time::Duration::from_secs(600)),
        Ok(other) => panic!("unknown process child role {other}"),
        Err(std::env::VarError::NotPresent) => sidecar(),
        Err(error) => panic!("{PROCESS_CHILD}: {error}"),
    }
}
