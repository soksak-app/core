//! The debug view of a window ([debug view](../../../docs/spec/debug.md)): opening records the statuses of the window through
//! `debugRecord` and lists the files of `logs/` through `debugFiles`, newest first; `core.debug.view` shows a text or a PNG file
//! that `debugRead` answers, `core.debug.list` shows the list again, `core.debug.save` saves a file through `debugSave`, and the
//! status `core.debug` reports the view. `core.debug.state` shows a state file as a tree and `core.debug.state.compare` lists the
//! paths whose values differ from another state file. `core.debug.timeline` shows the rows of the event files that `logQuery` answers,
//! which the filter, the older page and the context of a row change, and `core.debug.timeline.save` saves the selected rows. The shown
//! timeline follows the event files on `debug-log-changed` and tells the host through `debugFollow` whether it follows. A failed step
//! is the error of the view, which the error display shows, and the other steps still run.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use soksak_host::{arguments::decode, debug, windows::FollowRequest};
use soksak_workbench_gpuikit::{
    binder::Binder,
    debug::{
        DebugEntry, Difference, compare_states, parse_state, size_text, state_files, state_lines,
        time_text,
    },
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// PNG is a PNG image of one transparent pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// Host stands in for the host of a window: it records each host call with its argument and answers it with the answer that
/// `answers` holds for its name, the error that `refused` holds for its name, or null. A `debugRead` of a path that `reads` holds
/// answers the read of that path, and a `logQuery` answers the first page that `pages` holds.
#[derive(Clone, Default)]
struct Host {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    answers: Arc<Mutex<HashMap<String, Value>>>,
    refused: Arc<Mutex<HashMap<String, String>>>,
    reads: Arc<Mutex<HashMap<String, Value>>>,
    pages: Arc<Mutex<Vec<Result<Value, String>>>>,
}

impl Host {
    /// logs returns a host whose logs folder holds a state file, an event file and a capture, whose record writes the state file
    /// and the capture, and whose read answers the event file as text.
    fn logs() -> Self {
        let host = Self::default();
        host.answer("appearance", json!({"mode": "dark"}));
        host.answer(
            "appUpdateState",
            json!({"version": "1.0.0", "available": null}),
        );
        host.answer(
            "debugRecord",
            json!({"path": "logs/state-20261206T050000Z.json", "captures": ["/config/logs/captures/main.png"]}),
        );
        host.answer(
            "debugFiles",
            json!([
                {"path": "logs/captures/main.png", "size": 2048, "modified": 1_700_000_002_000_i64},
                {"path": "logs/events.jsonl", "size": 10, "modified": 1_700_000_001_000_i64},
                {"path": "logs/state-20261206T050000Z.json", "size": 300, "modified": 1_700_000_002_000_i64},
            ]),
        );
        host.answer(
            "debugRead",
            json!({"path": "logs/events.jsonl", "size": 10, "truncated": true, "kind": "text", "text": "first\n둘째\n"}),
        );
        host.answer("debugSave", json!({"saved": "/home/person/events.jsonl"}));
        // The host answers a layout preparation with its ticket and placements, which the placement of the debug view in the top
        // layer sends ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        host.answer("syncSurfaces", json!({"ticket": 1, "placements": []}));
        host
    }

    fn calls(&self) -> Calls {
        let host = self.clone();
        Arc::new(move |name, argument| {
            if roles::is_read(name, &argument) {
                return Ok(roles::status());
            }
            // The tab state store that the window reads when it opens is empty.
            if name == "workspace" && argument["kind"] == "tabState" {
                return Ok(Value::Null);
            }
            // The arguments decode as the handlers of HOST_CALLS decode them, with the request types of the host library.
            let decoded = match name {
                "debugRecord" => decode::<debug::RecordRequest>("request", &argument).map(drop),
                "debugRead" | "debugSave" => {
                    decode::<debug::SaveRequest>("request", &argument).map(drop)
                }
                "debugSaveText" => decode::<debug::TextRequest>("request", &argument)
                    .and_then(|request| request.validate()),
                "logQuery" => {
                    decode::<serde_json::Map<String, Value>>("request", &argument).map(drop)
                }
                "debugFollow" => decode::<FollowRequest>("request", &argument).map(drop),
                _ => Ok(()),
            };
            decoded.map_err(|error| format!("{name}: {error}"))?;
            host.calls
                .lock()
                .expect("the calls of the host")
                .push((name.to_string(), argument.clone()));
            if let Some(error) = host.refused.lock().expect("the refusals").get(name) {
                return Err(error.clone());
            }
            if name == "logQuery" {
                let mut pages = host.pages.lock().expect("the pages");
                if pages.is_empty() {
                    return Err(format!("logQuery {argument} has no page"));
                }
                return pages.remove(0);
            }
            if name == "debugRead"
                && let Some(read) = argument["path"]
                    .as_str()
                    .and_then(|path| host.reads.lock().expect("the reads").get(path).cloned())
            {
                return Ok(read);
            }
            let answers = host.answers.lock().expect("the answers");
            Ok(answers
                .get(name)
                .cloned()
                .or_else(|| plugin_state::answer(name))
                .unwrap_or(Value::Null))
        })
    }

    fn answer(&self, name: &str, value: Value) {
        self.answers
            .lock()
            .expect("the answers")
            .insert(name.to_string(), value);
    }

    fn refuse(&self, name: &str, error: &str) {
        self.refused
            .lock()
            .expect("the refusals")
            .insert(name.to_string(), error.to_string());
    }

    /// made returns the host calls of the name name with their arguments, in their order.
    fn made(&self, name: &str) -> Vec<Value> {
        self.calls
            .lock()
            .expect("the calls of the host")
            .iter()
            .filter(|(made, _)| made == name)
            .map(|(_, argument)| argument.clone())
            .collect()
    }
}

/// open opens a window of 1200 by 800 whose shell calls host and records its elements into the returned binder, and draws a frame.
fn open<'a>(
    app: &'a mut TestAppContext,
    host: &Host,
) -> (Entity<Shell>, Rc<Binder>, &'a mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let model = Model::declared("main", &environment, &[]).expect("the declared model");
    let calls = host.calls();
    let binder = Rc::new(Binder::default());
    let drawn = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(drawn, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, binder, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// perform runs command with params on the shell, as a press of its element does, and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
    redraw(cx);
}

/// status reads the status `core.debug` of the window of shell.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.debug"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
    .expect("the status core.debug")
}

/// failures returns the place and the text of each error that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// Opening records the statuses of the window, each with its name, no surface and its value or the error of its read, and lists the
/// files of `logs/` newest first, by the time of modification and then by the path.
#[test]
fn opening_records_the_statuses_and_lists_the_files_newest_first() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let (shell, binder, cx) = open(&mut app, &host);
    assert_eq!(status(&shell, cx)["open"], false);
    perform(&shell, cx, "core.debug.open", json!({}));
    let recorded = host.made("debugRecord");
    assert_eq!(recorded.len(), 1);
    let statuses = recorded[0]["workbench"]
        .as_array()
        .expect("the statuses of the window");
    let text = statuses
        .iter()
        .find(|status| status["name"] == "core.text")
        .expect("the status core.text");
    assert_eq!(text["surface"], Value::Null);
    assert!(text.get("result").is_some(), "{text}");
    assert!(
        statuses.iter().all(|status| status["surface"].is_null()
            && (status.get("result").is_some() != status.get("error").is_some())),
        "each status has its value or its error"
    );
    assert_eq!(
        status(&shell, cx),
        json!({
            "open": true,
            "recorded": "logs/state-20261206T050000Z.json",
            "captures": ["/config/logs/captures/main.png"],
            "entries": [
                {"path": "logs/captures/main.png", "size": 2048, "modified": 1_700_000_002_000_i64},
                {"path": "logs/state-20261206T050000Z.json", "size": 300, "modified": 1_700_000_002_000_i64},
                {"path": "logs/events.jsonl", "size": 10, "modified": 1_700_000_001_000_i64},
            ],
            "viewing": null,
            "timeline": null,
            "state": null,
            "scroll": 0.0,
            "operation": null,
            "error": null,
        })
    );
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
    // The list draws a row with the view and the save buttons for each file.
    for (name, drawn) in [
        ("core.debug.file", 3),
        ("core.debug.view", 3),
        ("core.debug.save", 3),
    ] {
        let count = binder
            .tree()
            .iter()
            .filter(|element| element.name == name)
            .count();
        assert_eq!(count, drawn, "{name}");
    }
    perform(&shell, cx, "core.debug.close", json!({}));
    assert_eq!(status(&shell, cx)["open"], false);
    assert_eq!(
        status(&shell, cx)["recorded"],
        "logs/state-20261206T050000Z.json",
        "closing keeps the result of the last record until the next opening"
    );
}

/// A failed record is the error of the view, which the error display shows, and the list is still read; a new opening starts with
/// no capture.
#[test]
fn a_failed_record_is_the_error_of_the_view_and_the_list_still_shows() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    host.refuse("debugRecord", "debug: the logs folder cannot be written");
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    let shown = status(&shell, cx);
    assert_eq!(shown["recorded"], Value::Null);
    assert_eq!(shown["captures"], json!([]));
    assert_eq!(shown["entries"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        shown["error"],
        "record: debug: the logs folder cannot be written"
    );
    assert_eq!(
        failures(&shell, cx),
        ["debug: record: debug: the logs folder cannot be written"]
    );
    host.refuse("debugFiles", "debug: no logs folder");
    perform(&shell, cx, "core.debug.close", json!({}));
    perform(&shell, cx, "core.debug.open", json!({}));
    assert_eq!(status(&shell, cx)["entries"], json!([]));
    assert_eq!(
        status(&shell, cx)["error"],
        "list: debug: no logs folder",
        "the error of the last failed step"
    );
}

/// `core.debug.view` shows the text that `debugRead` answers with its path, its size and whether its start was cut, and opens it
/// at its end; `core.debug.list` shows the list again; a PNG file shows as its image.
#[test]
fn a_viewed_file_shows_its_text_or_its_image_until_the_list_shows() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.view",
        json!({"path": "logs/events.jsonl"}),
    );
    assert_eq!(
        host.made("debugRead"),
        [json!({"path": "logs/events.jsonl"})]
    );
    assert_eq!(
        status(&shell, cx)["viewing"],
        json!({"path": "logs/events.jsonl", "size": 10, "truncated": true, "kind": "text", "length": 9, "loaded": true})
    );
    perform(&shell, cx, "core.debug.list", json!({}));
    assert_eq!(status(&shell, cx)["viewing"], Value::Null);
    host.answer(
        "debugRead",
        json!({"path": "logs/captures/main.png", "size": 70, "truncated": false, "kind": "image",
            "image": format!("data:image/png;base64,{PNG}")}),
    );
    perform(
        &shell,
        cx,
        "core.debug.view",
        json!({"path": "logs/captures/main.png"}),
    );
    assert_eq!(
        status(&shell, cx)["viewing"],
        json!({"path": "logs/captures/main.png", "size": 70, "truncated": false, "kind": "image", "length": 0, "loaded": true})
    );
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

/// The `length` of a shown text is its number of characters, Unicode scalar values ([status](../../../docs/spec/debug.md#status)),
/// so a text of a character outside the basic plane and a line break has the length 2.
#[test]
fn the_length_of_a_viewed_text_counts_its_characters() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    host.answer(
        "debugRead",
        json!({"path": "logs/events.jsonl", "size": 5, "truncated": false, "kind": "text", "text": "\u{1F600}\n"}),
    );
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.view",
        json!({"path": "logs/events.jsonl"}),
    );
    assert_eq!(status(&shell, cx)["viewing"]["length"], json!(2));
}

/// A read that the host refuses, or an image that is no PNG data address, is the error of the view and of the command, and the
/// view keeps what it showed.
#[test]
fn a_refused_read_is_the_error_of_the_view() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    host.refuse(
        "debugRead",
        "debug: logs/other.bin is no text: invalid UTF-8",
    );
    perform(
        &shell,
        cx,
        "core.debug.view",
        json!({"path": "logs/other.bin"}),
    );
    assert_eq!(
        status(&shell, cx)["error"],
        "view: debug: logs/other.bin is no text: invalid UTF-8"
    );
    assert_eq!(status(&shell, cx)["viewing"], Value::Null);
    host.refused.lock().expect("the refusals").clear();
    host.answer(
        "debugRead",
        json!({"path": "logs/a.png", "size": 3, "truncated": false, "kind": "image", "image": "data:image/gif;base64,AAAA"}),
    );
    perform(&shell, cx, "core.debug.view", json!({"path": "logs/a.png"}));
    assert_eq!(
        status(&shell, cx)["error"],
        "view: logs/a.png: the host answered an image without a PNG data address"
    );
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.view: view: debug: logs/other.bin is no text: invalid UTF-8",
            "core.debug.view: view: logs/a.png: the host answered an image without a PNG data address",
        ]
    );
}

/// `core.debug.save` saves a file through `debugSave` and keeps the operation, which a refused save leaves failed with its error;
/// every command of the view but opening fails while the view is closed.
#[test]
fn a_save_keeps_its_operation_and_a_closed_view_refuses_the_commands() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.list", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.save",
        json!({"path": "logs/events.jsonl"}),
    );
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.list: the debug view is not open",
            "core.debug.save: the debug view is not open",
        ]
    );
    assert_eq!(host.made("debugSave"), Vec::<Value>::new());
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.save",
        json!({"path": "logs/events.jsonl"}),
    );
    assert_eq!(
        host.made("debugSave"),
        [json!({"path": "logs/events.jsonl"})]
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save", "path": "logs/events.jsonl", "state": "done"})
    );
    host.refuse("debugSave", "debug: logs/gone.txt is no file");
    perform(
        &shell,
        cx,
        "core.debug.save",
        json!({"path": "logs/gone.txt"}),
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save", "path": "logs/gone.txt", "state": "failed"})
    );
    assert_eq!(
        status(&shell, cx)["error"],
        "save: debug: logs/gone.txt is no file"
    );
}

/// A size shows in bytes below 1 KiB and then in kilobytes and megabytes with one decimal, and a modification time shows in the time
/// zone of the system in the form of the language of the locale.
#[test]
fn the_facts_of_a_file_show_its_size_and_its_local_time() {
    assert_eq!(size_text(1023), "1023 B");
    assert_eq!(size_text(1536), "1.5 KB");
    assert_eq!(size_text(3 * 1024 * 1024), "3.0 MB");
    let zone = TimeZone::get("Asia/Seoul").expect("the time zone of Seoul");
    assert_eq!(
        time_text(1_700_000_001_000, "ko-KR", &zone),
        Ok("2023. 11. 15. 오전 7:13:21".to_string())
    );
    assert_eq!(
        time_text(1_700_000_001_000, "en-US", &zone),
        Ok("11/15/2023, 7:13:21 AM".to_string())
    );
    assert_eq!(
        time_text(1_700_000_001_000, "ko", &TimeZone::UTC),
        Ok("2023. 11. 14. 오후 10:13:21".to_string())
    );
}

/// event delivers the host event name with payload to the window of shell, as the application does, and draws the next frame.
fn event(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str, payload: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.debug_event(name, &payload, cx)));
    redraw(cx);
}

/// count returns the number of the elements of name in the last frame.
fn count(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name)
        .count()
}

/// The buttons of the debug view take the keyboard focus as the buttons of the page do: `core.focus.set` focuses the button that
/// saves the logs folder and `core.focus` reports it ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
#[test]
fn the_focus_command_focuses_a_button_of_the_debug_view() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    let answered = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer(
                "core.focus.set",
                &json!({"name": "core.debug.save-all"}),
                cx,
            )
        })
    });
    redraw(cx);
    assert_eq!(answered, Ok(Value::Null));
    let changed: Changed = Rc::new(|_, _| {});
    let focus = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.focus"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.focus");
    assert_eq!(
        focus,
        json!({"name": "core.debug.save-all", "index": 0, "surface": null})
    );
}

/// `core.debug.save-all` saves the logs folder through `debugSaveAll`, whose answer starts the write that `debug-save-progress`
/// counts and `debug-save-done` ends; the view shows the progress while the write runs and refuses a second save-all, and a failure
/// that the end reports is the error of the view.
#[test]
fn a_save_of_the_logs_folder_runs_until_its_end_and_refuses_a_second() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let saved = "/home/person/soksak-mygo-debug-20261206T050000Z.tar.gz";
    host.answer("debugSaveAll", json!({"saved": saved, "total": 4_194_304}));
    let (shell, binder, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    assert_eq!(count(&binder, "core.debug.save-all"), 1);
    assert_eq!(count(&binder, "core.debug.progress"), 0);
    perform(&shell, cx, "core.debug.save-all", json!({}));
    assert_eq!(host.made("debugSaveAll"), [Value::Null]);
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-all", "path": saved, "state": "running", "written": 0, "total": 4_194_304})
    );
    assert_eq!(count(&binder, "core.debug.progress"), 1);
    perform(&shell, cx, "core.debug.save-all", json!({}));
    assert_eq!(host.made("debugSaveAll").len(), 1, "no second save starts");
    assert_eq!(
        failures(&shell, cx),
        [format!(
            "core.debug.save-all: debug: a save of the logs folder is running: {saved}"
        )]
    );
    event(
        &shell,
        cx,
        "debug-save-progress",
        json!({"saved": saved, "written": 1_048_576, "total": 4_194_304}),
    );
    assert_eq!(status(&shell, cx)["operation"]["written"], 1_048_576);
    event(
        &shell,
        cx,
        "debug-save-done",
        json!({"saved": saved, "error": null}),
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-all", "path": saved, "state": "done", "written": 4_194_304, "total": 4_194_304})
    );
    assert_eq!(count(&binder, "core.debug.progress"), 0);
    perform(&shell, cx, "core.debug.save-all", json!({}));
    event(
        &shell,
        cx,
        "debug-save-done",
        json!({"saved": saved, "error": "disk full"}),
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-all", "path": saved, "state": "failed", "written": 0, "total": 4_194_304})
    );
    assert_eq!(status(&shell, cx)["error"], "save-all: disk full");
    assert_eq!(
        failures(&shell, cx)[1..],
        ["debug: save-all: disk full".to_string()]
    );
    event(&shell, cx, "debug-save-done", json!({"saved": 3}));
    assert_eq!(
        failures(&shell, cx)[2..],
        [
            "debug-save-done: debug-save-done carries {\"saved\":3}, which is no end of a save"
                .to_string()
        ]
    );
}

/// A save panel that the person cancels ends the save of the logs folder at once, and a refused save is the error of the view.
#[test]
fn a_cancelled_or_refused_save_of_the_logs_folder_ends_it() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    host.answer("debugSaveAll", json!({"saved": null}));
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.save-all", json!({}));
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-all", "path": null, "state": "done"})
    );
    host.refuse("debugSaveAll", "debug: the save panel cannot open");
    perform(&shell, cx, "core.debug.save-all", json!({}));
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-all", "path": null, "state": "failed"})
    );
    assert_eq!(
        failures(&shell, cx),
        ["core.debug.save-all: save-all: debug: the save panel cannot open"]
    );
}

/// SHOWN and OTHER are two state files of the list, whose texts STATE and COMPARED are.
const SHOWN: &str = "logs/state-20261206T050000Z.json";
const OTHER: &str = "logs/state-20261205T050000Z.json";

/// STATE is a state file of the gpuikit host, whose `workbench` is the array of the status entries that the workbench sent.
const STATE: &str = r#"{"time": "2026-12-06T05:00:00Z", "host": "gpuikit",
    "versions": {"core": "0.0.76", "os": "linux", "installed": []},
    "workbench": [{"name": "core.text", "surface": null, "result": {"size": 1}}],
    "windows": [{"label": "main"}], "extra": {"two words": true}}"#;

/// COMPARED is a state file that differs from STATE in its time, its system, a status value and its windows, lacks `extra` and adds
/// `only`.
const COMPARED: &str = r#"{"time": "2026-12-05T05:00:00Z", "host": "gpuikit",
    "versions": {"core": "0.0.76", "os": "darwin", "installed": []},
    "workbench": [{"name": "core.text", "surface": null, "result": {"size": 2}}],
    "windows": [], "only": 1}"#;

/// states returns a host whose logs folder holds the two state files and an event file, and whose read answers each by its path.
fn states() -> Host {
    let host = Host::logs();
    host.answer(
        "debugFiles",
        json!([
            {"path": SHOWN, "size": 300, "modified": 1_700_000_002_000_i64},
            {"path": OTHER, "size": 290, "modified": 1_700_000_001_000_i64},
            {"path": "logs/events.jsonl", "size": 10, "modified": 1_700_000_000_000_i64},
        ]),
    );
    let mut reads = host.reads.lock().expect("the reads");
    for (path, text) in [(SHOWN, STATE), (OTHER, COMPARED)] {
        reads.insert(
            path.to_string(),
            json!({"path": path, "size": text.len(), "truncated": false, "kind": "text", "text": text}),
        );
    }
    drop(reads);
    host
}

/// The tree of a state file has one line for each key in file order, indented two spaces by depth, with the JSON value of a value, the
/// number of the members of a container and `[index]` for an array element ([state](../../../docs/spec/debug.md#state)).
#[test]
fn a_state_file_shows_its_keys_in_file_order_as_tree_lines() {
    let state = parse_state(SHOWN, STATE, false).expect("the state file");
    assert_eq!(
        state_lines(&state),
        [
            "time: \"2026-12-06T05:00:00Z\"",
            "host: \"gpuikit\"",
            "versions {3}",
            "  core: \"0.0.76\"",
            "  os: \"linux\"",
            "  installed: []",
            "workbench [1]",
            "  [0] {3}",
            "    name: \"core.text\"",
            "    surface: null",
            "    result {1}",
            "      size: 1",
            "windows [1]",
            "  [0] {1}",
            "    label: \"main\"",
            "extra {1}",
            "  two words: true",
        ]
    );
    let entries = [
        "logs/events.jsonl",
        SHOWN,
        "logs/state-a/b.json",
        OTHER,
        "logs/state-x.jsonl",
    ]
    .map(|path| DebugEntry {
        path: path.to_string(),
        size: 1,
        modified: 0,
    });
    assert_eq!(state_files(&entries), [OTHER, SHOWN]);
}

/// A comparison lists the paths of the shown file whose value differs, in file order, and then the paths that only the other file has,
/// each as `path: <value in the shown file> -> <value in the other file>` with (none) for a value that a file lacks.
#[test]
fn a_comparison_lists_the_differing_paths_of_both_files() {
    let shown = parse_state(SHOWN, STATE, false).expect("the shown state file");
    let other = parse_state(OTHER, COMPARED, false).expect("the other state file");
    let differences = compare_states(&shown, &other);
    assert_eq!(
        differences.iter().map(Difference::line).collect::<Vec<_>>(),
        [
            "time: \"2026-12-06T05:00:00Z\" -> \"2026-12-05T05:00:00Z\"",
            "versions.os: \"linux\" -> \"darwin\"",
            "workbench[0].result.size: 1 -> 2",
            "windows[0].label: \"main\" -> (없음)",
            "extra[\"two words\"]: true -> (없음)",
            "windows: (없음) -> []",
            "only: (없음) -> 1",
        ]
    );
    assert_eq!(compare_states(&shown, &shown), Vec::<Difference>::new());
}

/// A state file that breaks the form of a state is refused with an error that names the file and what was found; the host of each
/// framework adapter, `gpuikit` among them, and a `workbench` object or array are accepted.
#[test]
fn a_file_that_is_no_state_is_refused_with_what_was_found() {
    let state = |change: &dyn Fn(&mut Value)| {
        let mut state: Value = serde_json::from_str(STATE).expect("the state text");
        change(&mut state);
        parse_state(SHOWN, &state.to_string(), false).map(drop)
    };
    for host in ["wailsv3", "tauriv2", "mygo", "gpuikit"] {
        assert_eq!(
            state(&|state| state["host"] = json!(host)),
            Ok(()),
            "{host}"
        );
    }
    assert_eq!(
        state(&|state| state["workbench"] = json!({"text": 1})),
        Ok(())
    );
    let refused = |change: &dyn Fn(&mut Value)| state(change).expect_err("a refused state file");
    assert_eq!(
        refused(&|state| state["host"] = json!("electron")),
        format!("{SHOWN}: host \"electron\" is not one of wailsv3, tauriv2, mygo, gpuikit")
    );
    assert_eq!(
        refused(&|state| state["time"] = json!(5)),
        format!("{SHOWN}: time must be a string, found 5")
    );
    assert_eq!(
        refused(&|state| drop(state.as_object_mut().map(|state| state.remove("time")))),
        format!("{SHOWN}: time must be a string, found undefined")
    );
    assert_eq!(
        refused(&|state| state["versions"] = json!([])),
        format!("{SHOWN}: versions must be an object, found []")
    );
    assert_eq!(
        refused(&|state| state["versions"] = json!({"core": "1", "os": "linux"})),
        format!(
            "{SHOWN}: versions must have exactly the members core, os and installed, found [\"core\",\"os\"]"
        )
    );
    assert_eq!(
        refused(&|state| state["workbench"] = json!("text")),
        format!("{SHOWN}: workbench must be an object or an array, found \"text\"")
    );
    assert_eq!(
        refused(&|state| state["windows"] = json!({})),
        format!("{SHOWN}: windows must be an array, found {{}}")
    );
    assert_eq!(
        parse_state(SHOWN, "[1, 2]", false).map(drop),
        Err(format!("{SHOWN}: not a state object: [1, 2]"))
    );
    assert_eq!(
        parse_state(SHOWN, STATE, true).map(drop),
        Err(format!(
            "{SHOWN}: the text was cut at the read limit, so the state cannot be read"
        ))
    );
    let broken = parse_state(SHOWN, "{", false)
        .map(drop)
        .expect_err("a broken text");
    assert!(
        broken.starts_with(&format!("{SHOWN}: not JSON: ")),
        "{broken}"
    );
}

/// `core.debug.state` shows a state file of the list as its tree with the list button and the comparison box, and the row of each
/// state file has the State button; `core.debug.state.compare` lists the differences with another state file, an empty `with` ends
/// the comparison, and `core.debug.list` shows the list again.
#[test]
fn a_shown_state_file_compares_with_another_until_the_list_shows() {
    let mut app = TestAppContext::single();
    let host = states();
    let (shell, binder, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    assert_eq!(count(&binder, "core.debug.state"), 2);
    assert_eq!(count(&binder, "core.debug.file"), 3);
    perform(&shell, cx, "core.debug.state", json!({"path": SHOWN}));
    assert_eq!(host.made("debugRead"), [json!({"path": SHOWN})]);
    assert_eq!(
        status(&shell, cx)["state"],
        json!({"path": SHOWN, "lines": 17, "with": null, "differences": 0})
    );
    assert_eq!(status(&shell, cx)["viewing"], Value::Null);
    for (name, drawn) in [
        ("core.debug.file", 0),
        ("core.debug.state.list", 1),
        ("core.debug.state.with", 1),
        ("core.debug.state.tree", 1),
        ("core.debug.state.line", 17),
        ("core.debug.state.differences", 1),
        ("core.debug.state.difference", 0),
    ] {
        assert_eq!(count(&binder, name), drawn, "{name}");
    }
    perform(
        &shell,
        cx,
        "core.debug.state.compare",
        json!({"with": OTHER}),
    );
    assert_eq!(
        status(&shell, cx)["state"],
        json!({"path": SHOWN, "lines": 17, "with": OTHER, "differences": 7})
    );
    assert_eq!(count(&binder, "core.debug.state.difference"), 7);
    perform(&shell, cx, "core.debug.state.compare", json!({"with": ""}));
    assert_eq!(
        status(&shell, cx)["state"],
        json!({"path": SHOWN, "lines": 17, "with": null, "differences": 0})
    );
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
    perform(&shell, cx, "core.debug.list", json!({}));
    assert_eq!(status(&shell, cx)["state"], Value::Null);
    assert_eq!(count(&binder, "core.debug.file"), 3);
}

/// A path that is not a state file of the list, a state file that is not text or breaks the form of a state, and a comparison with the
/// shown file or with no state shown are refused; a refused step is the error of the view and of the command.
#[test]
fn a_refused_state_or_comparison_is_the_error_of_the_view() {
    let mut app = TestAppContext::single();
    let host = states();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.state", json!({"path": SHOWN}));
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.state.compare",
        json!({"with": OTHER}),
    );
    perform(
        &shell,
        cx,
        "core.debug.state",
        json!({"path": "logs/events.jsonl"}),
    );
    assert_eq!(
        status(&shell, cx)["error"],
        "state: logs/events.jsonl is not a state file of the list"
    );
    host.reads.lock().expect("the reads").insert(
        OTHER.to_string(),
        json!({"path": OTHER, "size": 70, "truncated": false, "kind": "image", "image": format!("data:image/png;base64,{PNG}")}),
    );
    perform(&shell, cx, "core.debug.state", json!({"path": OTHER}));
    perform(&shell, cx, "core.debug.state", json!({"path": SHOWN}));
    assert_eq!(status(&shell, cx)["error"], Value::Null);
    perform(
        &shell,
        cx,
        "core.debug.state.compare",
        json!({"with": SHOWN}),
    );
    perform(
        &shell,
        cx,
        "core.debug.state.compare",
        json!({"with": OTHER}),
    );
    assert_eq!(
        status(&shell, cx)["state"],
        json!({"path": SHOWN, "lines": 17, "with": null, "differences": 0}),
        "a refused comparison keeps the shown state file"
    );
    assert_eq!(
        status(&shell, cx)["error"],
        format!("compare: {OTHER}: a state file must be text, found image")
    );
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.state: the debug view is not open".to_string(),
            "core.debug.state.compare: the debug state is not shown".to_string(),
            "core.debug.state: state: logs/events.jsonl is not a state file of the list"
                .to_string(),
            format!("core.debug.state: state: {OTHER}: a state file must be text, found image"),
            format!("core.debug.state.compare: compare: {SHOWN} is the shown state file"),
            format!(
                "core.debug.state.compare: compare: {OTHER}: a state file must be text, found image"
            ),
        ]
    );
}

/// WARNING is the warning beside the save button of the timeline rows.
const WARNING: &str = "저장한 파일에는 입력한 글자가 들어 있을 수 있다.";

/// event returns the event line of the host process with seq at the second second after 2023-11-14T22:13:20Z.
fn logged(seq: i64, second: i64) -> Value {
    json!({"ts_us": 1_700_000_000_000_000_i64 + second * 1_000_000, "seq": seq, "level": "info", "layer": "host",
        "event": "host.step", "fields": {"n": seq}})
}

/// row returns the row of a page of the event of logged.
fn row(seq: i64, second: i64) -> Value {
    json!({"role": "host", "boot": "1", "file": "logs/host-1.jsonl", "offset": seq * 100, "event": logged(seq, second)})
}

/// cursor returns the key of the row of row.
fn cursor(seq: i64, second: i64) -> Value {
    json!({"ts_us": 1_700_000_000_000_000_i64 + second * 1_000_000, "role": "host", "boot": "1", "seq": seq})
}

/// page returns an answer of `logQuery` with rows, the cursor next and the tail of the host process at seq tail.
fn page(rows: Vec<Value>, next: Value, tail: i64) -> Result<Value, String> {
    Ok(json!({"rows": rows, "next": next, "tail": {"host-1": tail},
        "scanned": {"logs": 1, "segments": 1, "read": 1, "lines": 1, "rebuilt": 0}, "rejected": []}))
}

/// line returns the text line of the event of logged.
fn line(seq: i64, second: i64) -> String {
    format!(
        "2023-11-14T22:13:{:02}.000000Z info host host.step n={seq}",
        20 + second
    )
}

/// lines returns the text lines of the held rows of the timeline of shell, with the indent of a context row.
fn lines(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let timeline = model.debug.timeline.as_ref().expect("the shown timeline");
        timeline
            .rows
            .iter()
            .map(|row| timeline.shown_line(row))
            .collect()
    })
}

/// timeline returns a host whose newest page holds the rows 2 and 3 with an older row before them.
fn timeline() -> Host {
    let host = Host::logs();
    host.pages
        .lock()
        .expect("the pages")
        .push(page(vec![row(3, 3), row(2, 2)], cursor(2, 2), 3));
    host
}

/// `core.debug.timeline` asks for the newest page of the channel other and shows its rows oldest first, each as the text line of its
/// event; `core.debug.timeline.older` puts the page before the oldest row in front of them, and a file of another schema shows as
/// `rejected: <error>`.
#[test]
fn a_timeline_shows_the_newest_page_and_then_the_older_rows() {
    let mut app = TestAppContext::single();
    let host = timeline();
    host.pages.lock().expect("the pages")[0]
        .as_mut()
        .expect("the newest page")["rejected"] = json!(["logs/host-0.jsonl: schema 2 is not 3"]);
    let (shell, binder, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    assert_eq!(count(&binder, "core.debug.timeline"), 1);
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(
        host.made("logQuery"),
        [json!({"channel": "other", "level": "trace", "order": "desc", "limit": 500})]
    );
    assert_eq!(
        status(&shell, cx)["timeline"],
        json!({"following": true, "appended": 0, "start": {"host-1": 3}, "tail": {"host-1": 3}, "held": 2, "older": true,
            "omitted": 0, "context": 0, "selected": 0, "warning": WARNING, "channel": "other", "level": "trace", "class": "",
            "layer": "all", "text": "", "event": "", "event_prefix": "", "surface": "", "session": "", "cid": "", "run": "",
            "from": "", "to": ""})
    );
    assert_eq!(lines(&shell, cx), [line(2, 2), line(3, 3)]);
    assert_eq!(
        failures(&shell, cx),
        ["debug: rejected: logs/host-0.jsonl: schema 2 is not 3"]
    );
    for (name, drawn) in [
        ("core.debug.file", 0),
        ("core.debug.timeline.list", 1),
        ("core.debug.timeline.older", 1),
        ("core.debug.timeline.channel", 1),
        ("core.debug.timeline.level", 1),
        ("core.debug.timeline.layer", 1),
        ("core.debug.timeline.event-prefix", 1),
        ("core.debug.timeline.to", 1),
        ("core.debug.timeline.rows", 1),
        ("core.debug.timeline.row", 2),
        ("core.debug.timeline.select", 2),
        ("core.debug.timeline.context", 2),
        ("core.debug.timeline.save", 1),
        ("core.debug.timeline.warning", 1),
    ] {
        assert_eq!(count(&binder, name), drawn, "{name}");
    }
    host.pages
        .lock()
        .expect("the pages")
        .push(page(vec![row(1, 1)], Value::Null, 3));
    perform(&shell, cx, "core.debug.timeline.older", json!({}));
    assert_eq!(
        host.made("logQuery")[1],
        json!({"channel": "other", "level": "trace", "order": "desc", "limit": 500, "after": cursor(2, 2)})
    );
    assert_eq!(lines(&shell, cx), [line(1, 1), line(2, 2), line(3, 3)]);
    assert_eq!(status(&shell, cx)["timeline"]["older"], false);
    assert_eq!(count(&binder, "core.debug.timeline.older"), 0);
    perform(&shell, cx, "core.debug.list", json!({}));
    assert_eq!(status(&shell, cx)["timeline"], Value::Null);
    assert_eq!(count(&binder, "core.debug.file"), 3);
}

/// `core.debug.timeline.filter` keeps the members that it does not give, sends the UTC times as microseconds and asks for the newest
/// page again; a time that is not a UTC time, a call without a member and a value that the query refuses are errors of the view, and
/// the shown rows stay.
#[test]
fn a_filter_asks_for_the_newest_page_again_and_a_refused_one_keeps_the_rows() {
    let mut app = TestAppContext::single();
    let host = timeline();
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    host.pages
        .lock()
        .expect("the pages")
        .push(page(vec![row(3, 3)], Value::Null, 3));
    perform(
        &shell,
        cx,
        "core.debug.timeline.filter",
        json!({"level": "warn", "text": "step", "layer": "host", "from": "2023-11-14T22:13:21.5Z"}),
    );
    assert_eq!(
        host.made("logQuery")[1],
        json!({"channel": "other", "level": "warn", "layer": "host", "text": "step", "from_us": 1_700_000_001_500_000_i64,
            "order": "desc", "limit": 500})
    );
    let shown = status(&shell, cx)["timeline"].clone();
    assert_eq!(
        (
            &shown["level"],
            &shown["text"],
            &shown["from"],
            &shown["held"]
        ),
        (
            &json!("warn"),
            &json!("step"),
            &json!("2023-11-14T22:13:21.5Z"),
            &json!(1)
        )
    );
    perform(
        &shell,
        cx,
        "core.debug.timeline.filter",
        json!({"to": "2023-02-30T00:00:00Z"}),
    );
    perform(&shell, cx, "core.debug.timeline.filter", json!({}));
    host.pages.lock().expect("the pages").push(Err(
        "log query event_prefix \"host.\" must not end with a dot".to_string(),
    ));
    perform(
        &shell,
        cx,
        "core.debug.timeline.filter",
        json!({"event_prefix": "host."}),
    );
    assert_eq!(lines(&shell, cx), [line(3, 3)]);
    assert_eq!(status(&shell, cx)["timeline"]["event_prefix"], "");
    assert_eq!(
        status(&shell, cx)["error"],
        "filter: log query event_prefix \"host.\" must not end with a dot"
    );
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.timeline.filter: filter: log query to \"2023-02-30T00:00:00Z\" is not a UTC time like 2026-10-08T22:53:20.123456Z",
            "core.debug.timeline.filter: timeline filter needs channel, level, class, layer, text, event, event_prefix, surface, session, cid, run, from, to",
            "core.debug.timeline.filter: filter: log query event_prefix \"host.\" must not end with a dot",
        ]
    );
}

/// `core.debug.timeline.select` selects a held row, `core.debug.timeline.context` brings the rows around a row in as context rows,
/// and `core.debug.timeline.save` saves the lines of the selected rows through `debugSaveText`; a save without a selected row and a
/// row that is not held are refused.
#[test]
fn selected_rows_save_as_their_lines_and_context_rows_show_indented() {
    let mut app = TestAppContext::single();
    let host = timeline();
    host.answer("debugSaveText", json!({"saved": "/home/person/rows.txt"}));
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    perform(&shell, cx, "core.debug.timeline.save", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.timeline.select",
        json!({"row": 2, "selected": true}),
    );
    perform(
        &shell,
        cx,
        "core.debug.timeline.select",
        json!({"row": 1, "selected": true}),
    );
    perform(
        &shell,
        cx,
        "core.debug.timeline.select",
        json!({"row": 1, "selected": true}),
    );
    assert_eq!(status(&shell, cx)["timeline"]["selected"], 1);
    let mut around = row(1, 1);
    around["context"] = json!(true);
    let mut chosen = row(2, 2);
    chosen["context"] = json!(false);
    host.pages
        .lock()
        .expect("the pages")
        .push(page(vec![around, chosen], Value::Null, 3));
    perform(&shell, cx, "core.debug.timeline.context", json!({"row": 0}));
    assert_eq!(
        host.made("logQuery")[1],
        json!({"channel": "other", "around": cursor(2, 2), "earlier": 5, "later": 5})
    );
    assert_eq!(
        lines(&shell, cx),
        [format!("  {}", line(1, 1)), line(2, 2), line(3, 3)]
    );
    assert_eq!(status(&shell, cx)["timeline"]["context"], 1);
    perform(
        &shell,
        cx,
        "core.debug.timeline.select",
        json!({"row": 0, "selected": true}),
    );
    perform(&shell, cx, "core.debug.timeline.save", json!({}));
    let saved = host.made("debugSaveText");
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0]["text"],
        format!("{}\n{}\n", line(1, 1), line(3, 3)),
        "the lines of the selected rows in timeline order without the indent of a context row"
    );
    let name = saved[0]["name"]
        .as_str()
        .expect("the name of the saved text");
    assert!(
        regex::Regex::new(r"^soksak-timeline-\d{8}T\d{6}Z\.txt$")
            .expect("the pattern of the name")
            .is_match(name),
        "{name}"
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"action": "save-rows", "path": name, "state": "done"})
    );
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.timeline.save: save-rows: no timeline row is selected",
            "core.debug.timeline.select: timeline row 2 is not one of the 2 rows",
        ]
    );
}

/// The commands of the timeline are refused while no timeline is shown, the older rows past the hold limit are refused, and a page
/// that the host refuses is the error of the view, which then shows no timeline.
#[test]
fn a_timeline_refuses_commands_without_rows_and_past_the_hold_limit() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let full = (1..=2000).rev().map(|seq| row(seq, seq)).collect();
    host.pages
        .lock()
        .expect("the pages")
        .push(page(full, cursor(1, 1), 2000));
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.timeline", json!({}));
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline.older", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(status(&shell, cx)["timeline"]["held"], 2000);
    perform(&shell, cx, "core.debug.timeline.older", json!({}));
    assert_eq!(host.made("logQuery").len(), 1, "no older page is asked for");
    host.pages
        .lock()
        .expect("the pages")
        .push(Err("logs/host-1.jsonl:4: not JSON: {".to_string()));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(status(&shell, cx)["timeline"], Value::Null);
    assert_eq!(
        failures(&shell, cx),
        [
            "core.debug.timeline: the debug view is not open",
            "core.debug.timeline.older: the debug timeline is not shown",
            "core.debug.timeline.older: older: the timeline holds 2000 rows; narrow the filter or the time",
            "core.debug.timeline: timeline: logs/host-1.jsonl:4: not JSON: {",
        ]
    );
}

/// notice delivers `debug-log-changed` of the file path to the window of shell, as the application does, and draws the next frame.
fn notice(shell: &Entity<Shell>, cx: &mut VisualTestContext, path: &str) {
    let payload = json!({"path": path, "size": 400, "notices": 1, "coalesced": 0});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.debug_log_changed(&payload, cx)));
    redraw(cx);
}

/// follows returns the state of each `debugFollow` call of host, in its order.
fn follows(host: &Host) -> Vec<Value> {
    host.made("debugFollow")
        .into_iter()
        .map(|call| call["following"].clone())
        .collect()
}

/// A notice of an event file asks for the rows after the tail page by page until no page follows and adds them; a notice of another
/// file and a notice while following stops ask for nothing, and resuming first reads what grew.
#[test]
fn a_followed_timeline_adds_the_rows_that_the_files_grew_by() {
    let mut app = TestAppContext::single();
    let host = timeline();
    let (shell, binder, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(count(&binder, "core.debug.timeline.follow"), 1);
    host.pages.lock().expect("the pages").extend([
        page(vec![row(4, 4)], cursor(4, 4), 4),
        page(vec![row(5, 5)], Value::Null, 5),
    ]);
    notice(&shell, cx, "logs/host-1.jsonl");
    let since = json!({"channel": "other", "level": "trace", "order": "asc", "limit": 500, "since": {"host-1": 3}});
    let mut after = since.clone();
    after["after"] = cursor(4, 4);
    assert_eq!(host.made("logQuery")[1..], [since, after]);
    assert_eq!(
        lines(&shell, cx),
        [line(2, 2), line(3, 3), line(4, 4), line(5, 5)]
    );
    let shown = status(&shell, cx)["timeline"].clone();
    assert_eq!(
        (&shown["appended"], &shown["start"], &shown["tail"]),
        (&json!(2), &json!({"host-1": 3}), &json!({"host-1": 5}))
    );
    notice(&shell, cx, "logs/state-20261206T050000Z.json");
    perform(
        &shell,
        cx,
        "core.debug.timeline.follow",
        json!({"on": false}),
    );
    notice(&shell, cx, "logs/host-1.jsonl");
    assert_eq!(host.made("logQuery").len(), 3, "no notice asked for rows");
    assert_eq!(status(&shell, cx)["timeline"]["following"], false);
    host.pages
        .lock()
        .expect("the pages")
        .push(page(vec![row(6, 6)], Value::Null, 6));
    perform(
        &shell,
        cx,
        "core.debug.timeline.follow",
        json!({"on": true}),
    );
    assert_eq!(
        host.made("logQuery")[3]["since"],
        json!({"host-1": 5}),
        "resuming reads what grew while stopped"
    );
    assert_eq!(status(&shell, cx)["timeline"]["appended"], 3);
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

/// Following past the hold limit leaves the oldest rows out and counts them in the note; a read that fails stops following and is the
/// error of the view.
#[test]
fn following_past_the_hold_limit_leaves_the_oldest_rows_out() {
    let mut app = TestAppContext::single();
    let host = Host::logs();
    let full = (1..=2000).rev().map(|seq| row(seq, seq)).collect();
    host.pages.lock().expect("the pages").extend([
        page(full, Value::Null, 2000),
        page(vec![row(2001, 2001), row(2002, 2002)], Value::Null, 2002),
    ]);
    let (shell, binder, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(count(&binder, "core.debug.timeline.omitted"), 0);
    notice(&shell, cx, "logs/host-1.debug.jsonl.2");
    let shown = status(&shell, cx)["timeline"].clone();
    assert_eq!(
        (&shown["held"], &shown["omitted"], &shown["older"]),
        (&json!(2000), &json!(2), &json!(true))
    );
    assert_eq!(count(&binder, "core.debug.timeline.omitted"), 1);
    assert_eq!(lines(&shell, cx)[0], line(3, 3));
    host.pages
        .lock()
        .expect("the pages")
        .push(Err("logs/host-1.jsonl:9: not JSON: {".to_string()));
    notice(&shell, cx, "logs/host-1.jsonl");
    assert_eq!(status(&shell, cx)["timeline"]["following"], false);
    assert_eq!(
        status(&shell, cx)["error"],
        "follow: logs/host-1.jsonl:9: not JSON: {"
    );
    assert_eq!(follows(&host), [json!(true), json!(false)]);
}

/// Only a window that follows receives the notices of the event log, so the view tells the host each start and stop of following:
/// the shown timeline, a stop and a resume, the list of files and the close of the view; the same state again tells nothing, and a
/// refused call shows as `follow: <text>` ([following](../../../docs/spec/debug.md#following)).
// contract: debug.follow.view-tells-whether-it-follows
#[test]
fn the_view_tells_the_host_whether_it_follows() {
    let mut app = TestAppContext::single();
    let host = timeline();
    host.pages.lock().expect("the pages").extend([
        page(Vec::new(), Value::Null, 3),
        page(vec![row(3, 3)], Value::Null, 3),
        page(vec![row(3, 3)], Value::Null, 3),
    ]);
    let (shell, _, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    perform(
        &shell,
        cx,
        "core.debug.timeline.follow",
        json!({"on": false}),
    );
    perform(
        &shell,
        cx,
        "core.debug.timeline.follow",
        json!({"on": false}),
    );
    perform(
        &shell,
        cx,
        "core.debug.timeline.follow",
        json!({"on": true}),
    );
    perform(&shell, cx, "core.debug.list", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    perform(&shell, cx, "core.debug.close", json!({}));
    assert_eq!(
        follows(&host),
        [true, false, true, false, true, false].map(Value::from)
    );
    host.refuse("debugFollow", "refused");
    perform(&shell, cx, "core.debug.open", json!({}));
    perform(&shell, cx, "core.debug.timeline", json!({}));
    assert_eq!(failures(&shell, cx), ["debug: follow: refused"]);
    assert_eq!(status(&shell, cx)["error"], "follow: refused");
}
