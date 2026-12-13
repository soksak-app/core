//! The workbench of the application builds one shell for each window from the environment declaration and the installed plugins, and
//! delivers the events of the host to the shell of their window ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)).

use std::sync::Arc;

use gpui_kit::{Context, IntoElement, Render, TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use soksak_host::framework::{Manager, Window};
use soksak_host::windows::{WindowData, Windows, register_records};
use soksak_host_test_support::test_framework::{FixtureFrontend, application};
use soksak_workbench_gpuikit::app::{App, EVENTS_LEFT};

/// window returns the window main of an application of the test framework, registered with the records of a new window.
fn window() -> Window {
    let app = application();
    app.manage(Windows::default());
    register_records(
        &app.state::<Windows>(),
        "main",
        Arc::new(WindowData::default()),
    );
    app.window_of(Arc::new(FixtureFrontend::at_address(
        "main",
        "app/index.html?project=one",
    )))
}

/// environment returns an environment declaration whose new space holds the card main with one tab of notes.
fn environment() -> Value {
    json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}})
}

/// Blank is the root view of the window of a test, which draws nothing.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut gpui_kit::Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
    }
}

/// open returns a GPUI window of the test platform.
fn open(app: &mut TestAppContext) -> &mut VisualTestContext {
    app.update(gpui_kit::init);
    let (_, cx) = app.add_window_view(|_, _| Blank);
    cx
}

#[test]
fn the_workbench_builds_the_shell_of_a_window_and_delivers_its_events() {
    let mut app = TestAppContext::single();
    let cx = open(&mut app);
    let workbench = App::new(environment(), Box::new(|_| Ok(json!({"plugins": []}))));
    let host = window();
    let built = cx.update(|window, cx| workbench.build(&host, window, cx).map(drop));
    assert_eq!(built, Ok(()));
    let emit = |cx: &mut VisualTestContext, name: &str, payload: Value| {
        cx.update(|window, cx| workbench.emit(&host, name, &payload, window, cx))
    };
    assert_eq!(emit(cx, "appearance", json!({"mode": "dark"})), Ok(()));
    assert_eq!(emit(cx, EVENTS_LEFT[0], Value::Null), Ok(()));
    // The window follows the reduced motion override of the application, which the host publishes with the event motion {reduce}.
    assert!(!EVENTS_LEFT.contains(&"motion"));
    assert_eq!(emit(cx, "motion", json!({"reduce": true})), Ok(()));
    // The start of the workbench installs the view source event stream of its window, whose events the window receives.
    for name in [
        "view-source-registered",
        "view-source-ended",
        "view-call",
        "view-reply",
        "view-process-ended",
        "view-stopped",
        "view-responsiveness",
        "view-presentation-abandoned",
    ] {
        assert_eq!(emit(cx, name, Value::Null), Ok(()), "{name}");
    }
    assert_eq!(emit(cx, "notification-shown", Value::Null), Ok(()));
    // The window reads the plugin state again at each change of the plugin folders, whose count the settings menu shows.
    assert_eq!(
        emit(cx, "plugins-folders-changed", json!({"folders": 1})),
        Ok(())
    );
    // The window reads the workspace snapshot again at each change of the store.
    assert_eq!(emit(cx, "workspace-changed", Value::Null), Ok(()));
    // The window reads what changes without an event again when it becomes the key window.
    assert_eq!(emit(cx, "window-active", Value::Null), Ok(()));
    // The debug view reads the progress and the end of a save of the logs folder.
    let saved = "/home/person/logs.tar.gz";
    assert_eq!(
        emit(
            cx,
            "debug-save-progress",
            json!({"saved": saved, "written": 1, "total": 2})
        ),
        Ok(())
    );
    assert_eq!(
        emit(
            cx,
            "debug-save-done",
            json!({"saved": saved, "error": null})
        ),
        Ok(())
    );
    assert_eq!(
        emit(cx, "unheard", Value::Null),
        Err("the gpuikit workbench reads no event unheard".to_string())
    );
    // No host call answered, so the start of the window still opens the project of its address, and the workbench writes that project
    // to the address at its end: the next start opens it ([project opening](../../../docs/spec/projects.md#project-opening)).
    cx.update(|_, cx| workbench.close(&host, cx));
    assert_eq!(host.address().as_deref(), Some("index.html?project=one"));
    assert_eq!(
        emit(cx, "appearance", json!({"mode": "dark"})),
        Err("the event appearance arrived for window main, which has no workbench".to_string())
    );
}

/// An installation that cannot be read starts the window without plugins, while an installed plugins document that cannot be read or
/// has another form, or an environment declaration that the model refuses, builds no workbench
/// ([serving installed plugins](../../../docs/spec/installation.md#serving-installed-plugins)).
#[test]
fn a_window_whose_installed_plugins_document_cannot_be_read_builds_no_workbench() {
    let mut app = TestAppContext::single();
    let cx = open(&mut app);
    let host = window();
    let unread = App::new(
        environment(),
        Box::new(|_| Ok(json!({"error": "installed.json is not valid JSON"}))),
    );
    let built = cx.update(|window, cx| unread.build(&host, window, cx).map(drop));
    assert_eq!(built, Ok(()));
    let workbench = App::new(
        environment(),
        Box::new(|_| Err("installed plugins: expected value at line 1 column 1".to_string())),
    );
    let built = cx.update(|window, cx| workbench.build(&host, window, cx).map(drop));
    assert_eq!(
        built,
        Err("installed plugins: expected value at line 1 column 1".to_string())
    );
    let other = App::new(environment(), Box::new(|_| Ok(json!({"plugins": 1}))));
    let built = cx.update(|window, cx| other.build(&host, window, cx).map(drop));
    assert_eq!(
        built,
        Err(
            r#"installed plugins: the document is {"plugins":1}, not {plugins} or {error}"#
                .to_string()
        )
    );
    let refused = App::new(json!({}), Box::new(|_| Ok(json!({"plugins": []}))));
    let built = cx.update(|window, cx| refused.build(&host, window, cx).map(drop));
    assert_eq!(
        built,
        Err("environment.json: workspace.grid is null, not an object".to_string())
    );
}
