//! Runs the contract cases of the file watch library (docs/spec/file-watch.md#cases, docs/spec/cases/file-watch/cases.json) against
//! a backend: the crate of this folder, or a candidate backend that the same runner judges (packages/watch/candidates). The runner
//! performs each operation of a case on the files itself and judges the events that the backend delivers. The feature `cases`
//! builds it. The runner of the Go package (packages/watch/go/cases/runner.go) has the same rules.

#[path = "platform/platform.rs"]
mod platform;

use platform::{descriptor_count, limit_descriptors, restore_descriptors};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The contract of the library that a case judges. `watch` answers after the system holds every path; the same paths and recursion
/// give the same watch. `held` answers the paths whose system watch the backend holds, each once. The function that the
/// constructor receives names the watch whose paths changed.
pub trait Backend {
    fn watch(&self, paths: &[PathBuf], recursive: bool) -> Result<String, String>;
    fn unwatch(&self, watch: &str) -> Result<(), String>;
    fn held(&self) -> Result<Vec<PathBuf>, String>;
    fn close(self: Box<Self>) -> Result<(), String>;
}

/// The function that a backend calls with the watch of each event.
pub type Changed = Arc<dyn Fn(&str) + Send + Sync>;

/// Makes a backend that calls the function with the watch of each event.
pub type NewBackend<'a> = &'a dyn Fn(Changed) -> Result<Box<dyn Backend>, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CaseFile {
    #[allow(dead_code)]
    description: String,
    event_bound_ms: u64,
    settle_ms: u64,
    cases: Vec<CaseSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseSpec {
    id: String,
    #[serde(rename = "descriptorLimit", default)]
    descriptor_limit: u64,
    steps: Vec<Step>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct Step {
    op: String,
    expect: String,
    repeat: usize,
    steps: Vec<Step>,
    path: String,
    text: String,
    handle: String,
    from: String,
    to: String,
    count: usize,
    watch: String,
    watches: Vec<String>,
    paths: Vec<String>,
    recursive: bool,
    relative: bool,
    refused: String,
}

/// docs/spec/cases/file-watch/cases.json of the repository that holds this file, or the file that SOKSAK_WATCH_CASES names for a
/// candidate that runs outside the repository.
fn case_file_path() -> PathBuf {
    match std::env::var_os("SOKSAK_WATCH_CASES") {
        Some(path) => PathBuf::from(path),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/spec/cases/file-watch/cases.json"),
    }
}

fn read_cases() -> CaseFile {
    let path = case_file_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{}: {error}", path.display()),
    };
    let file: CaseFile = match serde_json::from_str(&text) {
        Ok(file) => file,
        Err(error) => panic!("{}: {error}", path.display()),
    };
    assert!(
        file.event_bound_ms > 0 && file.settle_ms > 0 && !file.cases.is_empty(),
        "{}: eventBoundMs, settleMs and cases are required",
        path.display()
    );
    file
}

/// Runs every case of the case file against a new backend of each case and returns the result of each case by its id. A case whose
/// id does not hold the text of SOKSAK_WATCH_CASE, when it is set, is not run.
pub fn run_cases(new_backend: NewBackend) -> Vec<(String, Result<(), String>)> {
    let file = read_cases();
    let only = match std::env::var("SOKSAK_WATCH_CASE") {
        Ok(text) => Some(text),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => panic!("SOKSAK_WATCH_CASE: {error}"),
    };
    let mut results = Vec::new();
    for spec in &file.cases {
        if only.as_deref().is_some_and(|text| !spec.id.contains(text)) {
            continue;
        }
        let start = Instant::now();
        let mut longest = Duration::ZERO;
        let mut count = 0;
        // The folder of the case is removed after the limit is restored, and a removal that fails fails the case.
        let result = tempfile::tempdir()
            .map_err(|error| error.to_string())
            .and_then(|folder| {
                let saved =
                    (spec.descriptor_limit > 0).then(|| limit_descriptors(spec.descriptor_limit));
                let result = match &saved {
                    Some(Err(_)) => Ok(()),
                    _ => run_case(
                        &file,
                        spec,
                        folder.path(),
                        new_backend,
                        &mut longest,
                        &mut count,
                    ),
                };
                let result = match saved {
                    Some(Ok(saved)) => result.and(restore_descriptors(saved)),
                    Some(Err(error)) => Err(error),
                    None => result,
                };
                let path = folder.path().display().to_string();
                result.and(
                    folder
                        .close()
                        .map_err(|error| format!("remove the folder {path} of the case: {error}")),
                )
            });
        match &result {
            Ok(()) => eprintln!(
                "file-watch case {}: pass, {count} events, longest wait {} ms, {} ms in all",
                spec.id,
                longest.as_millis(),
                start.elapsed().as_millis()
            ),
            Err(error) => eprintln!("file-watch case {}: fail: {error}", spec.id),
        }
        results.push((spec.id.clone(), result));
    }
    results
}

/// Asserts that every case passed, naming each that failed.
pub fn assert_cases(results: &[(String, Result<(), String>)]) {
    let failed: Vec<String> = results
        .iter()
        .filter_map(|(id, result)| result.as_ref().err().map(|error| format!("{id}: {error}")))
        .collect();
    assert!(
        failed.is_empty(),
        "file-watch cases failed:\n{}",
        failed.join("\n")
    );
}

#[derive(Default)]
struct Events {
    list: Vec<(String, [u8; 32])>,
}

struct Shared {
    root: PathBuf,
    events: Mutex<Events>,
    arrived: Condvar,
}

impl Shared {
    /// The events of the case.
    fn events(&self) -> MutexGuard<'_, Events> {
        // default: the events are a list that each holder only appends to or reads, so a panic while it was held leaves a whole
        // list behind.
        self.events.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits at most `timeout` for an event to arrive and returns the events.
    fn wait<'a>(
        &self,
        events: MutexGuard<'a, Events>,
        timeout: Duration,
    ) -> MutexGuard<'a, Events> {
        let (events, _) = self
            .arrived
            // timer bound backend event: a backend that misses a change, or the end of the events of one change, gives no
            // event, so each wait for an event is bounded by the times of the case file.
            .wait_timeout(events, timeout)
            // default: the events are a list that each holder only appends to or reads, so a panic while it was held leaves a
            // whole list behind.
            .unwrap_or_else(PoisonError::into_inner);
        events
    }
}

struct CaseRun<'a> {
    file: &'a CaseFile,
    shared: Arc<Shared>,
    backend: Option<Box<dyn Backend>>,
    baseline: usize,
    handles: HashMap<String, File>,
    answers: HashMap<String, String>,
    longest: Duration,
    /// The number of events that had arrived when the operations since the last expectation began.
    mark: usize,
    pending: bool,
    /// The operations since the last expectation, for the report of a failure.
    done: Vec<String>,
}

fn run_case(
    file: &CaseFile,
    spec: &CaseSpec,
    folder: &Path,
    new_backend: NewBackend,
    longest: &mut Duration,
    count: &mut usize,
) -> Result<(), String> {
    // The real path, which no symbolic link of the system (/var, /tmp) precedes, so a path that a backend reports is the path
    // that the case names.
    let root = dunce::canonicalize(folder).map_err(|error| error.to_string())?;
    let shared = Arc::new(Shared {
        root,
        events: Mutex::new(Events::default()),
        arrived: Condvar::new(),
    });
    let deliver = shared.clone();
    let changed: Changed = Arc::new(move |watch: &str| {
        // The read of the case folder at the moment of the event: a reader that reads once after the event must see the change
        // that the event reports.
        let digest = tree_digest(&deliver.root);
        deliver.events().list.push((watch.to_string(), digest));
        deliver.arrived.notify_all();
    });
    let backend = new_backend(changed).map_err(|error| format!("make the backend: {error}"))?;
    let mut run = CaseRun {
        file,
        shared,
        backend: Some(backend),
        baseline: descriptor_count()?,
        handles: HashMap::new(),
        answers: HashMap::new(),
        longest: Duration::ZERO,
        mark: 0,
        pending: false,
        done: Vec::new(),
    };
    let result = run.steps(&spec.steps, None);
    run.handles.clear();
    let closed = run.backend.take().unwrap().close();
    *longest = run.longest;
    *count = run.shared.events().list.len();
    result?;
    closed.map_err(|error| format!("close the backend: {error}"))
}

fn text(value: &str, round: Option<usize>) -> String {
    match round {
        Some(round) => value.replace("{i}", &round.to_string()),
        None => value.to_string(),
    }
}

fn describe(step: &Step, round: Option<usize>) -> String {
    let named = match step.op.as_str() {
        "rename" => format!("{} {} to {}", step.op, step.from, step.to),
        "watch" | "unwatch" => format!("{} {}", step.op, step.watch),
        "append" | "close" => format!("{} {}", step.op, step.handle),
        _ => format!("{} {}", step.op, step.path),
    };
    match round {
        Some(round) => format!("round {round}: {}", text(&named, Some(round))),
        None => named,
    }
}

impl CaseRun<'_> {
    fn backend(&self) -> &dyn Backend {
        self.backend.as_deref().unwrap()
    }

    /// The absolute path of a path of the case file, whose elements `/` separates: each element is joined with the separator of the
    /// platform, so the path is clean on Windows too, where `/` in a path is no clean separator.
    fn path(&self, relative: &str, round: Option<usize>) -> PathBuf {
        text(relative, round)
            .split('/')
            .fold(self.shared.root.clone(), |path, element| path.join(element))
    }

    fn event_count(&self) -> usize {
        self.shared.events().list.len()
    }

    fn steps(&mut self, steps: &[Step], round: Option<usize>) -> Result<(), String> {
        for step in steps {
            if step.repeat > 0 {
                for index in 0..step.repeat {
                    self.steps(&step.steps, Some(index))?;
                }
            } else if !step.op.is_empty() {
                self.operation(step, round)?;
            } else if !step.expect.is_empty() {
                self.expectation(step, round)?;
            } else {
                return Err("a step has no op, expect or repeat".into());
            }
        }
        Ok(())
    }

    fn operation(&mut self, step: &Step, round: Option<usize>) -> Result<(), String> {
        if !self.pending {
            self.pending = true;
            self.mark = self.event_count();
            self.done.clear();
        }
        self.done.push(describe(step, round));
        let fail = |error: std::io::Error| format!("{}: {error}", describe(step, round));
        match step.op.as_str() {
            "mkdir" => std::fs::create_dir_all(self.path(&step.path, round)).map_err(fail)?,
            "write" => std::fs::write(self.path(&step.path, round), text(&step.text, round))
                .map_err(fail)?,
            "files" => {
                let folder = self.path(&step.path, round);
                std::fs::create_dir_all(&folder).map_err(fail)?;
                for index in 0..step.count {
                    std::fs::write(folder.join(format!("file{index}")), text(&step.text, round))
                        .map_err(fail)?;
                }
            }
            "open" => {
                let handle = OpenOptions::new()
                    .append(true)
                    .open(self.path(&step.path, round))
                    .map_err(fail)?;
                self.handles.insert(step.handle.clone(), handle);
            }
            "append" => {
                let handle = self
                    .handles
                    .get_mut(&step.handle)
                    .ok_or_else(|| format!("no open handle {}", step.handle))?;
                handle
                    .write_all(text(&step.text, round).as_bytes())
                    .map_err(fail)?;
            }
            "close" => {
                self.handles
                    .remove(&step.handle)
                    .ok_or_else(|| format!("no open handle {}", step.handle))?;
            }
            "rename" => std::fs::rename(self.path(&step.from, round), self.path(&step.to, round))
                .map_err(fail)?,
            "remove" => {
                let path = self.path(&step.path, round);
                if path.is_dir() {
                    std::fs::remove_dir_all(path).map_err(fail)?;
                } else {
                    std::fs::remove_file(path).map_err(fail)?;
                }
            }
            "watch" => {
                let paths: Vec<PathBuf> = step
                    .paths
                    .iter()
                    .map(|path| {
                        if step.relative {
                            PathBuf::from(text(path, round))
                        } else {
                            self.path(path, round)
                        }
                    })
                    .collect();
                let answer = self.backend().watch(&paths, step.recursive);
                if !step.refused.is_empty() {
                    return match answer {
                        Err(error) if error.contains(&step.refused) => Ok(()),
                        other => Err(format!(
                            "watch {paths:?}: want a refusal that holds {:?}, got {other:?}",
                            step.refused
                        )),
                    };
                }
                let answer = answer.map_err(|error| {
                    format!("watch {paths:?} recursive {}: {error}", step.recursive)
                })?;
                self.answers.insert(text(&step.watch, round), answer);
            }
            "unwatch" => {
                let name = text(&step.watch, round);
                let answer = self
                    .answers
                    .get(&name)
                    .ok_or_else(|| format!("no watch {name}"))?
                    .clone();
                self.backend().unwatch(&answer)?;
            }
            other => return Err(format!("unknown op {other}")),
        }
        Ok(())
    }

    fn answer(&self, name: &str, round: Option<usize>) -> Result<String, String> {
        let name = text(name, round);
        self.answers
            .get(&name)
            .cloned()
            .ok_or_else(|| format!("no watch {name}"))
    }

    fn expectation(&mut self, step: &Step, round: Option<usize>) -> Result<(), String> {
        let mark = self.mark;
        self.pending = false;
        let bound = Duration::from_millis(self.file.event_bound_ms);
        match step.expect.as_str() {
            "changed" => {
                let answer = self.answer(&step.watch, round)?;
                let want = tree_digest(&self.shared.root);
                let began = Instant::now();
                let mut events = self.shared.events();
                loop {
                    if events.list[mark..]
                        .iter()
                        .any(|(watch, digest)| *watch == answer && *digest == want)
                    {
                        break;
                    }
                    let left = bound.saturating_sub(began.elapsed());
                    if left.is_zero() {
                        return Err(format!(
                            "no event of watch {} within {} ms after {}, with a read that sees the change",
                            text(&step.watch, round),
                            self.file.event_bound_ms,
                            self.done.join(", ")
                        ));
                    }
                    events = self.shared.wait(events, left);
                }
                drop(events);
                self.longest = self.longest.max(began.elapsed());
                self.settle();
            }
            "quiet" => {
                let answer = self.answer(&step.watch, round)?;
                // The bound of the wait for an event: an event that arrives within it is an event of the change.
                let began = Instant::now();
                let mut events = self.shared.events();
                loop {
                    if events.list[mark..]
                        .iter()
                        .any(|(watch, _)| *watch == answer)
                    {
                        return Err(format!(
                            "watch {} delivered an event after {}",
                            text(&step.watch, round),
                            self.done.join(", ")
                        ));
                    }
                    let left = bound.saturating_sub(began.elapsed());
                    if left.is_zero() {
                        break;
                    }
                    events = self.shared.wait(events, left);
                }
            }
            "same" => {
                let first = self.answer(&step.watches[0], round)?;
                for name in &step.watches[1..] {
                    let answer = self.answer(name, round)?;
                    if answer != first {
                        return Err(format!(
                            "watch {} is {first:?} and watch {name} is {answer:?}, want one watch",
                            step.watches[0]
                        ));
                    }
                }
            }
            "held" => {
                let held = self.backend().held().map_err(|error| {
                    format!(
                        "read the held paths after {}: {error}",
                        self.done.join(", ")
                    )
                })?;
                let mut got: Vec<String> = held
                    .iter()
                    .map(|path| match path.strip_prefix(&self.shared.root) {
                        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
                        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
                        Err(_) => path.to_string_lossy().into_owned(),
                    })
                    .collect();
                got.sort();
                let mut want = step.paths.clone();
                want.sort();
                if got != want {
                    return Err(format!(
                        "the watcher holds {got:?} after {}, want {want:?}",
                        self.done.join(", ")
                    ));
                }
            }
            "released" => {
                self.settle();
                let count = descriptor_count()? - self.handles.len();
                if count != self.baseline {
                    return Err(format!(
                        "the process holds {count} descriptors after the unwatch, want {} as before the first watch",
                        self.baseline
                    ));
                }
            }
            other => return Err(format!("unknown expectation {other}")),
        }
        Ok(())
    }

    /// Takes the events that arrive until none arrives for settleMs, bounded by eventBoundMs: a backend coalesces the events of one
    /// change over a window, and the next change is judged by its own events.
    fn settle(&self) {
        let quiet = Duration::from_millis(self.file.settle_ms);
        let bound = Duration::from_millis(self.file.event_bound_ms);
        let began = Instant::now();
        let mut events = self.shared.events();
        loop {
            let seen = events.list.len();
            let wait = quiet.min(bound.saturating_sub(began.elapsed()));
            if wait.is_zero() {
                return;
            }
            events = self.shared.wait(events, wait);
            if events.list.len() == seen {
                return;
            }
        }
    }
}

/// Reads the case folder: the path, the kind and the bytes of each entry, in the order of the paths.
fn tree_digest(root: &Path) -> [u8; 32] {
    let mut entries = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        entries.push(folder.clone());
        // A folder that a change removed during the read is read as absent.
        let Ok(listing) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in listing.flatten() {
            let path = entry.path();
            match std::fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_dir() => folders.push(path),
                Ok(_) => entries.push(path),
                Err(_) => {}
            }
        }
    }
    entries.sort();
    let mut hash = Sha256::new();
    for path in entries {
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        hash.update(path.as_os_str().as_encoded_bytes());
        hash.update(if metadata.is_dir() {
            &b"\0true\0"[..]
        } else {
            &b"\0false\0"[..]
        });
        if metadata.is_file()
            && let Ok(data) = std::fs::read(&path)
        {
            hash.update(&data);
        }
        hash.update([0]);
    }
    hash.finalize().into()
}
