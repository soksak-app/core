//! The event writer of the workbench of a window ([writers](../../../docs/spec/logging.md#writers)): the window delivers
//! `workbench.start` and a record `workbench.record.error` of each error that it shows to the writer of the host through the host
//! call `log`, each event with the start of the workbench and the clocks of its occurrence, and shows a batch that the host refuses
//! without a record of it.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Shell},
};

/// Host is what the host of a test holds: the requests of the host call `log` in order and the refusal of the next batch.
#[derive(Default)]
struct Host {
    logs: Vec<Value>,
    refuse: Option<String>,
}

/// environment is a window whose workspace holds one empty card.
fn environment() -> Value {
    json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}})
}

/// open opens a window of 1200 by 800 that shows the project home, whose host is host, and draws a frame.
fn open(
    app: &mut TestAppContext,
    host: Arc<Mutex<Host>>,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let model = Model::declared("main", &environment(), &[]).expect("the declared model");
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "log" => {
            let mut host = host.lock().expect("the host");
            host.logs.push(argument["request"].clone());
            match host.refuse.take() {
                Some(refusal) => Err(refusal),
                None => Ok(Value::Null),
            }
        }
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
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

/// events returns the events of every batch that the host received, in order.
fn events(host: &Arc<Mutex<Host>>) -> Vec<Value> {
    let host = host.lock().expect("the host");
    host.logs
        .iter()
        .inspect(|request| assert_eq!(request["action"], "batch", "{request}"))
        .flat_map(|request| request["events"].as_array().cloned().unwrap_or_default())
        .collect()
}

/// fail runs `core.toasts.list` with a parameter of another form, whose refusal the window shows.
fn fail(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.toasts.list", &json!({"open": "yes"}), cx)
        })
    });
    redraw(cx);
}

/// shown returns the errors that the window shows as `<place>: <text>`.
fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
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

#[test]
fn the_window_writes_its_start_and_each_error_that_it_shows() {
    let mut app = TestAppContext::single();
    let host = Arc::new(Mutex::new(Host::default()));
    let (shell, cx) = open(&mut app, host.clone());
    let written = events(&host);
    assert_eq!(written.len(), 1, "{written:?}");
    let begun = &written[0];
    assert_eq!(begun["event"], "workbench.start");
    assert_eq!(begun["level"], "info");
    assert_eq!(begun["fields"]["url"], "gpuikit://workbench");
    assert!(
        begun["fields"]["started_at"]
            .as_u64()
            .is_some_and(|at| at > 0),
        "{begun}"
    );
    let start = begun["start"].as_str().expect("the start").to_string();
    assert_eq!(start.len(), 36, "the start is a UUID: {start}");

    fail(&shell, cx);
    let written = events(&host);
    assert_eq!(written.len(), 2, "{written:?}");
    let record = &written[1];
    assert_eq!(record["event"], "workbench.record.error");
    assert_eq!(record["level"], "error");
    assert_eq!(record["start"], start.as_str());
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert_eq!(failures.len(), 1);
    assert_eq!(
        record["fields"],
        json!({"where": failures[0].place, "text": failures[0].text})
    );
    for event in &written {
        assert!(event["ts_us"].as_u64().is_some_and(|ts| ts > 0), "{event}");
        assert!(
            event["mono_ns"].as_u64().is_some_and(|mono| mono > 0),
            "{event}"
        );
    }
    assert!(written[0]["ts_us"].as_u64() <= written[1]["ts_us"].as_u64());
    assert!(written[0]["mono_ns"].as_u64() <= written[1]["mono_ns"].as_u64());
}

#[test]
fn a_record_cuts_its_place_and_text_to_their_bounds() {
    let mut model = Model::declared("main", &environment(), &[]).expect("the declared model");
    model.fail(&"p".repeat(1100), "é".repeat(5000));
    let record = &model.events[0];
    assert_eq!(record.event, "workbench.record.error");
    assert_eq!(record.fields["where"].as_str().map(str::len), Some(1024));
    assert_eq!(record.fields["text"].as_str().map(str::len), Some(8192));
    assert_eq!(record.fields["truncated"], true);
    assert_eq!(
        model.failures[0].text,
        "é".repeat(5000),
        "the window shows the whole text"
    );
}

#[test]
fn a_refused_batch_shows_its_error_without_a_record() {
    let mut app = TestAppContext::single();
    let host = Arc::new(Mutex::new(Host::default()));
    let (shell, cx) = open(&mut app, host.clone());
    host.lock().expect("the host").refuse = Some("events[0]: level must be one of error".into());
    fail(&shell, cx);
    redraw(cx);
    let shown = shown(&shell, cx);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(
        shown[1],
        "workbench log: events[0]: level must be one of error"
    );
    assert_eq!(
        events(&host).len(),
        2,
        "the refusal of the writer leaves through no batch"
    );
}

/// run sends the request `command.run` id of name with params from core and draws the frames that answer it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64, name: &str, params: Value) {
    let request = json!({"id": id, "method": "command.run",
        "params": {"name": name, "params": params, "caller": {"kind": "core"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(cx);
    redraw(cx);
}

#[test]
fn every_command_request_records_workbench_command() {
    let mut app = TestAppContext::single();
    let host = Arc::new(Mutex::new(Host::default()));
    let (shell, cx) = open(&mut app, host.clone());
    run(&shell, cx, 7, "core.toasts.list", json!({"open": true}));
    run(&shell, cx, 8, "core.toasts.list", json!({"open": "yes"}));
    let commands: Vec<Value> = events(&host)
        .into_iter()
        .filter(|event| event["event"] == "workbench.command")
        .collect();
    assert_eq!(commands.len(), 2, "{commands:?}");
    assert_eq!(commands[0]["level"], "debug");
    assert_eq!(commands[0]["fields"]["name"], "core.toasts.list");
    assert_eq!(commands[0]["fields"]["ok"], true);
    assert!(commands[0]["fields"]["micros"].is_u64(), "{}", commands[0]);
    assert_eq!(commands[1]["level"], "warn");
    assert_eq!(commands[1]["fields"]["ok"], false);
    let error = commands[1]["fields"]["error"].as_str().expect("the error");
    assert!(
        error.starts_with("-32602: "),
        "the code and the text: {error}"
    );
}
