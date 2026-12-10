//! The application update of a window: the window reads the candidate of the registry through `appUpdateState` when it starts and
//! the plugins that judge it through `pluginsState`, the status `core.app` reports them with the operation of `core.app.update`, and
//! `core.app.release` opens the release page of the candidate
//! ([application update](../../../docs/spec/installation.md#application-update)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    app_update::release_page,
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// RELEASE is the URL of the file of a published release of core 2.0.0.
const RELEASE: &str =
    "https://github.com/soksak-app/core/releases/download/v2.0.0/soksak-2.0.0-darwin-arm64.zip";

/// listed returns a version of the registry index whose range of core is engine.
fn listed(version: &str, engine: &str) -> Value {
    json!({
        "version": version,
        "release": {"url": format!("https://example.com/{version}.zip"), "sha256": "0".repeat(64)},
        "engines": {"soksak": engine},
        "sidecars": {},
        "plugins": {},
    })
}

/// entry returns a plugin of the registry index with versions.
fn entry(id: &str, versions: Vec<Value>) -> Value {
    json!({
        "id": id, "package": format!("@example/{id}"), "name": id, "description": id, "license": "MIT",
        "repository": format!("https://github.com/example/{id}"), "maker": "example", "categories": [],
        "updated": "2026-01-01", "installs": 0, "versions": versions,
    })
}

/// plugins returns the answer of `pluginsState` of a host whose installed plugins alpha, beta and delta have the version 1.0.0 and
/// gamma 9.9.9, which the index does not list: alpha 1.0.0 and beta take core ^1.0.0, alpha 1.1.0 and 1.2.0 take ^2.0.0 and its
/// 1.3.0 is revoked, and delta takes core >=1.0.0.
fn plugins() -> Value {
    let record = |version: &str| json!({"version": version, "path": format!("plugins/x/{version}"), "enabled": true, "sidecars": {}});
    json!({
        "core": "1.0.0", "registry": "https://example.com/index.json", "folders": 4, "firstRun": false, "starter": null,
        "held": [],
        "installed": {"format": 1, "sidecars": {}, "plugins": {
            "beta": record("1.0.0"), "alpha": record("1.0.0"), "gamma": record("9.9.9"), "delta": record("1.0.0"),
        }},
        "index": {"format": 1, "sidecars": [], "packs": [], "plugins": [
            entry("alpha", vec![listed("1.0.0", "^1.0.0"), listed("1.1.0", "^2.0.0"), listed("1.2.0", "^2.0.0"), listed("1.3.0", "^2.0.0")]),
            entry("beta", vec![listed("1.0.0", "^1.0.0")]),
            entry("gamma", vec![listed("1.0.0", "^1.0.0")]),
            entry("delta", vec![listed("1.0.0", ">=1.0.0")]),
        ], "revoked": {"sidecars": [], "plugins": [{"id": "alpha", "version": "1.3.0", "reason": "broken"}]}},
    })
}

/// Host stands in for the host of a window: it records each host call with its argument and answers it with the answer that
/// `answers` holds for its name, the error that `refused` holds for its name, or null.
#[derive(Clone, Default)]
struct Host {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    answers: Arc<Mutex<HashMap<String, Value>>>,
    refused: Arc<Mutex<HashMap<String, String>>>,
}

impl Host {
    /// listing returns a host that runs core 1.0.0 and lists the candidate 2.0.0 whose release is at url, or no candidate for None, and
    /// no outdated sidecar.
    fn listing(url: Option<&str>) -> Self {
        let host = Self::default();
        let available = url.map_or(
            Value::Null,
            |url| json!({"version": "2.0.0", "release": {"url": url, "sha256": "0".repeat(64)}}),
        );
        host.answer("appearance", json!({"mode": "dark"}));
        host.answer(
            "appUpdateState",
            json!({"version": "1.0.0", "available": available}),
        );
        host.answer("pluginsState", plugins());
        host.answer("sidecarsOutdated", json!([]));
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        host.answer("syncSurfaces", json!({"ticket": 1, "placements": []}));
        host.answer(
            "appUpdateStage",
            json!({"bundle": "/config/updates/2.0.0/Soksak.app"}),
        );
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

    /// made returns the names of the host calls whose name starts with prefix, in their order.
    fn made(&self, prefix: &str) -> Vec<(String, Value)> {
        self.calls
            .lock()
            .expect("the calls of the host")
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .cloned()
            .collect()
    }
}

/// open opens a window of 1200 by 800 whose shell calls host, and draws a frame.
fn open<'a>(
    app: &'a mut TestAppContext,
    host: &Host,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let model = Model::declared("main", &environment, &[]).expect("the declared model");
    let calls = host.calls();
    let (shell, cx) = app.add_window_view(move |window, cx| {
        Shell::new(Rc::new(Binder::default()), model, calls, window, cx)
    });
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

/// perform runs command on the shell, as a press of its element does, and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &json!({}), cx)));
    redraw(cx);
}

/// status reads the status `core.app` of the window of shell.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.app"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
    .expect("the status core.app")
}

/// failures returns the place and the text of each error that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    })
}

#[test]
fn the_release_page_is_the_tag_page_of_a_published_release_file() {
    assert_eq!(
        release_page(RELEASE).as_deref(),
        Some("https://github.com/soksak-app/core/releases/tag/v2.0.0")
    );
    assert_eq!(release_page("file:///releases/soksak-2.0.0.zip"), None);
    assert_eq!(
        release_page("https://github.com/soksak-app/core/blob/v2.0.0/soksak-2.0.0.zip"),
        None
    );
}

/// The window reads the candidate and the plugins when it starts, and `core.app` reports the candidate, its release page, and the
/// installed plugins whose installed version does not take the candidate, each with its newest version that is not revoked and takes
/// it; a plugin whose installed version the index does not list is not judged.
#[test]
fn core_app_reports_the_candidate_and_the_plugins_that_do_not_take_it() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some(RELEASE));
    let (shell, cx) = open(&mut app, &host);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        status(&shell, cx),
        json!({
            "version": "1.0.0",
            "available": {"version": "2.0.0", "release": "https://github.com/soksak-app/core/releases/tag/v2.0.0"},
            "operation": null,
            "error": null,
            "incompatible": [
                {"id": "alpha", "installed": "1.0.0", "range": "^1.0.0", "compatible": "1.2.0"},
                {"id": "beta", "installed": "1.0.0", "range": "^1.0.0", "compatible": null},
            ],
        })
    );
}

/// A window without a candidate reads the plugins only for the counts of the project home, and `core.app.update` fails without a host
/// call.
#[test]
fn core_app_update_without_a_candidate_fails() {
    let mut app = TestAppContext::single();
    let host = Host::listing(None);
    let (shell, cx) = open(&mut app, &host);
    assert_eq!(
        host.made("plugins"),
        [("pluginsState".to_string(), Value::Null)],
        "the one read of the plugins is that of the counts of the project home"
    );
    assert_eq!(status(&shell, cx)["available"], Value::Null);
    perform(&shell, cx, "core.app.update");
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.app.update".to_string(),
            "no application update is available".to_string()
        )]
    );
    assert_eq!(
        host.made("appUpdateSt").len(),
        1,
        "only the read of the start"
    );
    assert_eq!(host.made("appUpdateApply"), []);
}

/// A failed read of the candidate is the error of `core.app`, which then reports no candidate.
#[test]
fn a_failed_read_is_the_error_of_core_app() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some(RELEASE));
    host.refuse("appUpdateState", "the index is unreadable");
    let (shell, cx) = open(&mut app, &host);
    let read = status(&shell, cx);
    assert_eq!(
        (
            &read["version"],
            &read["available"],
            &read["error"],
            &read["incompatible"]
        ),
        (
            &Value::Null,
            &Value::Null,
            &json!("the index is unreadable"),
            &json!([])
        )
    );
}

/// `core.app.release` opens the release page of the candidate through `linkOpen`.
#[test]
fn core_app_release_opens_the_release_page() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some(RELEASE));
    let (shell, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.app.release");
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.made("linkOpen"),
        [(
            "linkOpen".to_string(),
            json!({"url": "https://github.com/soksak-app/core/releases/tag/v2.0.0"})
        )]
    );
}

/// A candidate whose release URL names no published release has no release page, and `core.app.release` fails without opening.
#[test]
fn a_release_url_that_is_no_published_release_has_no_release_page() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some("file:///releases/soksak-2.0.0.zip"));
    let (shell, cx) = open(&mut app, &host);
    assert_eq!(
        status(&shell, cx)["available"],
        json!({"version": "2.0.0", "release": null})
    );
    perform(&shell, cx, "core.app.release");
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.app.release".to_string(),
            "the application update has no release page".to_string()
        )]
    );
    assert_eq!(host.made("linkOpen"), []);
}

/// `core.app.update` stages the candidate and applies the staged bundle, and `core.app` reports the operation `applying`.
#[test]
fn core_app_update_stages_and_applies_the_candidate() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some(RELEASE));
    let (shell, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.app.update");
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.made("appUpdateSt")
            .into_iter()
            .chain(host.made("appUpdateApply"))
            .collect::<Vec<_>>(),
        [
            ("appUpdateState".to_string(), Value::Null),
            ("appUpdateStage".to_string(), json!({"version": "2.0.0"})),
            (
                "appUpdateApply".to_string(),
                json!({"bundle": "/config/updates/2.0.0/Soksak.app"})
            ),
        ]
    );
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"state": "applying", "version": "2.0.0", "error": null})
    );
}

/// A failed stage is the operation `failed` of `core.app` with its error, shows as the error `settings core app` of the core update
/// row, the message that the update of `<version>` failed with `<error>`, and applies nothing.
#[test]
fn a_failed_stage_is_the_failed_operation_of_core_app() {
    let mut app = TestAppContext::single();
    let host = Host::listing(Some(RELEASE));
    host.refuse("appUpdateStage", "no space");
    let (shell, cx) = open(&mut app, &host);
    perform(&shell, cx, "core.app.update");
    assert_eq!(
        status(&shell, cx)["operation"],
        json!({"state": "failed", "version": "2.0.0", "error": "no space"})
    );
    assert_eq!(
        failures(&shell, cx),
        [(
            "settings core app".to_string(),
            "2.0.0 업데이트하지 못했습니다: no space".to_string()
        )]
    );
    assert_eq!(host.made("appUpdateApply"), []);
}

/// active delivers `window-active` to the window of shell, as the host does when the window becomes the key window, and runs the
/// pending work without drawing a frame.
fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
    cx.run_until_parked();
}

/// The window reads the plugin counts and the candidate again each time it becomes the key window, because the registry sends no
/// change event; a read that finds the counts, the candidate or the failure that the window already holds notifies no view, so a
/// change of the key window redraws no window for it.
#[test]
fn the_key_window_reads_the_candidate_again_and_redraws_only_for_a_change() {
    let mut app = TestAppContext::single();
    let host = Host::listing(None);
    let (shell, cx) = open(&mut app, &host);
    let notified = Rc::new(Cell::new(0));
    let _observed = cx.update(|_, cx| {
        let notified = notified.clone();
        cx.observe(&shell, move |_, _| notified.set(notified.get() + 1))
    });
    active(&shell, cx);
    assert_eq!(
        host.made("appUpdateState").len(),
        2,
        "the start and the key window"
    );
    assert_eq!(
        host.made("pluginsState").len(),
        2,
        "the plugin counts of the start and of the key window"
    );
    assert_eq!(
        notified.get(),
        0,
        "the same candidate and plugin counts notify no view"
    );
    host.answer(
        "appUpdateState",
        json!({"version": "1.0.0", "available": {"version": "2.0.0", "release": {"url": RELEASE, "sha256": "0".repeat(64)}}}),
    );
    active(&shell, cx);
    assert_eq!(status(&shell, cx)["available"]["version"], "2.0.0");
    assert_eq!(notified.get(), 1, "a new candidate notifies the view");
    host.refuse("appUpdateState", "offline");
    active(&shell, cx);
    active(&shell, cx);
    assert_eq!(status(&shell, cx)["error"], "offline");
    assert_eq!(notified.get(), 2, "the same failure notifies no view again");
    assert_eq!(failures(&shell, cx), []);
}
