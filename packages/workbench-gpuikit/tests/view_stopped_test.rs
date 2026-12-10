//! The stop of a view in a window of the GPUI test platform: the event `view-stopped` of the host gives the surface of its tab the
//! failed state, which shows its reason through the error display path and draws the Reload control of the card, whose press runs
//! `core.tab.reload` of the tab; the reload restarts the view through the host and ends the failed state
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    shell::{Model, Project, Shell},
};

/// The reason of the fourth failure of a view within 300 seconds, which the host sends with `view-stopped`.
const REASON: &str =
    "the view failed 4 times within 300 seconds and is created again when its tab is reopened";

/// model returns the model of a window that loaded the plugin probe, whose surface is a view, and shows the project p, whose space
/// s1 holds the card a with the tabs a1, active, and a2.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "probe", "title": "Probe"}]},
    }}});
    let manifests = [
        json!({"id": "probe", "name": "Probe", "mark": "P", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab =
        |id: &str| json!({"id": id, "plugin": "probe", "title": id, "origin": {"directory": null}});
    let card = json!({"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("a2")]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 1,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": card}, "leader": "a", "lastCard": 1, "focusedId": "a"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Window is a window of the tests: its binder, its shell and the surface of each `viewReload` call that the host received.
struct Window<'a> {
    binder: Rc<Binder>,
    shell: Entity<Shell>,
    reloads: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests and whose host keeps each `viewReload` call, and draws
/// a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let reloads = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = app.add_window_view({
        let (binder, reloads) = (binder.clone(), reloads.clone());
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                "viewReload" => {
                    reloads
                        .lock()
                        .expect("the reloads")
                        .push(argument["surface"].clone());
                    Ok(Value::Null)
                }
                "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
                _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
            });
            Shell::new(binder, model(), calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window {
        binder,
        shell,
        reloads,
        cx,
    }
}

/// redraw runs the pending work of the window, draws the next frame and runs the work that the frame started.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

impl Window<'_> {
    /// update runs change on the shell and draws the next frame.
    fn update(&mut self, change: impl FnOnce(&mut Shell, &mut gpui_kit::Context<Shell>)) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| shell.update(cx, change));
        redraw(self.cx);
    }

    /// stopped delivers payload, the event `view-stopped` of the host.
    fn stopped(&mut self, payload: Value) {
        self.update(|shell, cx| shell.view_stopped(&payload, cx));
    }

    /// failures returns the place and the text of each error that the window shows.
    fn failures(&mut self) -> Vec<(String, String)> {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| (failure.place.clone(), failure.text.clone()))
                .collect()
        })
    }

    /// controls returns the drawn elements of the name core.tab.reload.
    fn controls(&self) -> Vec<Element> {
        self.binder
            .tree()
            .into_iter()
            .filter(|element| element.name == "core.tab.reload" && element.bounds.is_some())
            .collect()
    }

    /// press runs the press handler of element and draws the next frame.
    fn press(&mut self, element: &Element) {
        let press = element
            .press
            .clone()
            .expect("the element has a press handler");
        self.cx.update(|window, cx| press(window, cx));
        redraw(self.cx);
    }

    /// reloads takes the surfaces of the `viewReload` calls that the host received since the last take.
    fn reloads(&self) -> Vec<Value> {
        std::mem::take(&mut *self.reloads.lock().expect("the reloads"))
    }
}

/// The failed state of the surface of the shown tab shows the reason through the error display path, and the card draws the
/// Reload control, whose press restarts the view through the host and ends the failed state with its error.
#[gpui_kit::test]
fn a_stopped_view_shows_its_reason_and_a_reload_control_that_restarts_it(app: &mut TestAppContext) {
    let mut window = open(app);
    assert!(
        window.controls().is_empty(),
        "a surface that did not stop draws no reload control"
    );
    window.stopped(json!({"surface": "a1", "plugin": "probe", "reason": REASON}));
    assert_eq!(
        window.failures(),
        [("surface a1".to_string(), format!("표면 오류 · {REASON}"))]
    );
    let controls = window.controls();
    assert_eq!(
        controls.len(),
        1,
        "the card of the failed surface draws one reload control"
    );
    assert_eq!(controls[0].facts.params, Some(json!({"tab": "a1"})));
    window.press(&controls[0]);
    assert_eq!(window.reloads(), [json!("a1")]);
    assert_eq!(
        window.failures(),
        [],
        "the reload ends the failed state and its error"
    );
    assert!(
        window.controls().is_empty(),
        "the restarted surface draws no reload control"
    );
}

/// A stop of the surface of a tab that the card does not show keeps its error and draws no control in the card, and a reload of that
/// tab, whose view the last placement does not hold, is refused with the tab and keeps the failed state.
#[gpui_kit::test]
fn a_refused_reload_keeps_the_failed_state(app: &mut TestAppContext) {
    let mut window = open(app);
    window.stopped(json!({"surface": "a2", "plugin": "probe", "reason": REASON}));
    assert!(
        window.controls().is_empty(),
        "the card shows a1, whose surface did not stop"
    );
    window.update(|shell, cx| {
        shell.view_stopped(
            &json!({"surface": "a2", "plugin": "probe", "reason": REASON}),
            cx,
        );
    });
    assert_eq!(
        window.failures(),
        [("surface a2".to_string(), format!("표면 오류 · {REASON}"))],
        "a second stop with the same reason shows its error once"
    );
    window.update(|shell, cx| {
        shell.perform("core.tab.reload", &json!({"tab": "a2"}), cx);
    });
    assert_eq!(window.reloads(), Vec::<Value>::new());
    assert_eq!(
        window.failures(),
        [
            ("surface a2".to_string(), format!("표면 오류 · {REASON}")),
            (
                "core.tab.reload".to_string(),
                "tab a2 has no view".to_string()
            ),
        ]
    );
}

/// An event that names no surface, plugin or reason, or an empty reason, changes no surface and shows its error.
#[gpui_kit::test]
fn a_stop_without_a_surface_or_a_reason_shows_its_error(app: &mut TestAppContext) {
    let mut window = open(app);
    for payload in [
        Value::Null,
        json!({"surface": "a1", "plugin": "probe", "reason": ""}),
        json!({"surface": "a1", "reason": REASON}),
    ] {
        window.stopped(payload.clone());
        assert_eq!(
            window.failures().last(),
            Some(&(
                "view stopped".to_string(),
                format!("the event view-stopped {payload} names no surface, plugin and reason")
            ))
        );
    }
    assert_eq!(window.failures().len(), 3);
    assert!(window.controls().is_empty());
}
