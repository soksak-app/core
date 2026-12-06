//! The debug view of a window ([debug view](../../../docs/spec/debug.md)): opening records the statuses of the window through
//! `debugRecord` and lists the files of `logs/` through `debugFiles`, newest first; `core.debug.view` shows a text or a PNG file
//! that `debugRead` answers, `core.debug.list` shows the list again, `core.debug.save` saves a file through `debugSave`, and the
//! status `core.debug` reports the view. A failed step is the error of the view, which the error display shows, and the other steps
//! still run.

use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use soksak_host::{arguments::decode, debug};
use soksak_workbench_gpuikit::{
    binder::Binder,
    debug::{size_text, time_text},
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// PNG is a PNG image of one transparent pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// Host stands in for the host of a window: it records each host call with its argument and answers it with the answer that
/// `answers` holds for its name, the error that `refused` holds for its name, or null.
#[derive(Clone, Default)]
struct Host {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    answers: Arc<Mutex<HashMap<String, Value>>>,
    refused: Arc<Mutex<HashMap<String, String>>>,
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
        host
    }

    fn calls(&self) -> Calls {
        let host = self.clone();
        Arc::new(move |name, argument| {
            // The arguments decode as the handlers of HOST_CALLS decode them, with the request types of the host library.
            let decoded = match name {
                "debugRecord" => decode::<debug::RecordRequest>("request", &argument).map(drop),
                "debugRead" | "debugSave" => {
                    decode::<debug::SaveRequest>("request", &argument).map(drop)
                }
                _ => Ok(()),
            };
            decoded.map_err(|error| format!("{name}: {error}"))?;
            host.calls
                .lock()
                .expect("the calls of the host")
                .push((name.to_string(), argument));
            if let Some(error) = host.refused.lock().expect("the refusals").get(name) {
                return Err(error.clone());
            }
            let answers = host.answers.lock().expect("the answers");
            Ok(answers.get(name).cloned().unwrap_or(Value::Null))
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
