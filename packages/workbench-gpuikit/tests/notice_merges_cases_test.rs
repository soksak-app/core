//! The merge of notices by their key on the notice center of the gpuikit workbench: each case of
//! `docs/spec/cases/notice-merges.json`, which the page and the mygo workbench run as well
//! ([notices](../../../docs/spec/notifications.md#notices)).

use std::sync::atomic::{AtomicI64, Ordering};

use gpui_kit::{px, size};
use jiff::{SignedDuration, ZonedDateTime};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    commands::ModelCommand,
    notices::{Clock, NoticePlace, counted_title},
    shell::{Model, Project},
};

/// NOW is the time of the window of the tests.
const NOW: &str = "2026-12-06T10:00:00+09:00[+09:00]";

/// PASSED is the milliseconds that the steps advance of the running case let pass since [NOW]; the one test of this file runs the
/// cases one after another.
static PASSED: AtomicI64 = AtomicI64::new(0);

/// now returns [NOW] and the time that the steps advance let pass.
fn now() -> ZonedDateTime {
    let start: ZonedDateTime = NOW.parse().expect("the time of the tests");
    start
        .checked_add(SignedDuration::from_millis(PASSED.load(Ordering::SeqCst)))
        .expect("the time of the case")
}

/// model returns the model of a window at [NOW] that loaded the plugin acme, which declares the command acme.retry, and shows the
/// project p, whose space holds the cards a, b and c with the active tabs t1, t2 and t3 of acme titled build, logs and shell, and
/// the card c has the focus.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let manifests = [
        json!({"id": "acme", "name": "Acme", "mark": "A", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"command": [{"name": "acme.retry"}]}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.clock = Clock(now);
    let card = |card: &str, tab: &str, title: &str| {
        json!({"card": card, "data": {"activeId": tab, "tabs": [
            {"id": tab, "plugin": "acme", "title": title, "origin": {"directory": null}},
        ]}})
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.25, "node": card("a", "t1", "build")},
        {"share": 0.25, "node": card("b", "t2", "logs")},
        {"share": 0.5, "node": card("c", "t3", "shell")},
    ]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "named": 2, "spaces": [
            {"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 3, "focusedId": "c"}},
        ]}),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// run runs the center command command with params on model and returns its answer.
fn run(model: &mut Model, command: &str, params: Value) -> Value {
    model
        .notice_command(command, &params)
        .unwrap_or_else(|refusal| panic!("{command} {params}: {}", refusal.message))
}

#[test]
fn each_notice_merge_case_gives_its_entries() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/notice-merges.json"
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("read notice-merges.json"))
            .expect("notice-merges.json is JSON");
    for each in file["cases"].as_array().expect("cases") {
        PASSED.store(0, Ordering::SeqCst);
        let mut model = model();
        let mut ids: Vec<Value> = Vec::new();
        for step in each["steps"].as_array().expect("steps") {
            if let Some(passed) = step["advance"].as_i64() {
                // The timer of the window ends at the time of the first toast that closes, and closes the toasts whose time passed.
                let end = PASSED.load(Ordering::SeqCst) + passed;
                while let Some(next) = model.next_timer_end() {
                    if PASSED.load(Ordering::SeqCst) + next > end {
                        break;
                    }
                    PASSED.fetch_add(next, Ordering::SeqCst);
                    model.end_timers();
                }
                PASSED.store(end, Ordering::SeqCst);
                ids.push(Value::Null);
            } else if step["toggle"] == json!(true) {
                model
                    .run(ModelCommand::NoticesToggle, &json!({}))
                    .expect("core.notices.toggle");
                ids.push(Value::Null);
            } else if let Some(at) = step["hold"].as_u64() {
                // default: a hold names a step that showed a notice, whose id is a text. The hold of the
                // merge cases is the hold of the toast of the notice.
                model.hold_notice(
                    ids[at as usize].as_str().unwrap_or_default(),
                    NoticePlace::Toast,
                    true,
                );
                ids.push(Value::Null);
            } else if let Some(at) = step["release"].as_u64() {
                // default: a release names a step that showed a notice, whose id is a text.
                model.hold_notice(
                    ids[at as usize].as_str().unwrap_or_default(),
                    NoticePlace::Toast,
                    false,
                );
                ids.push(Value::Null);
            } else if let Some(card) = step["focus"].as_str() {
                model.appearance = Some("dark".into());
                model
                    .card_command(
                        "core.card.focus",
                        &json!({"card": card}),
                        &Binder::default(),
                        Some(size(px(1000.), px(700.))),
                    )
                    .expect("core.card.focus");
                ids.push(Value::Null);
            } else if step["clearAll"] == json!(true) {
                run(&mut model, "core.notices.clear-all", json!({}));
                ids.push(Value::Null);
            } else if step["quiet"] == json!(true) {
                model.common.insert("quietToasts".into(), json!(true));
                ids.push(Value::Null);
            } else if let Some(stored) = step.get("restore") {
                model
                    .notices
                    .take_stored(&json!({"format": 2, "notices": stored}), &now())
                    .expect("the stored entries");
                ids.push(Value::Null);
            } else if let Some(show) = step.get("show") {
                let mut params = json!({"kind": show["kind"], "title": show["title"]});
                match show["source"].as_str() {
                    Some("plugin") => params["plugin"] = json!("acme"),
                    Some("card a") => params["card"] = json!("a"),
                    Some("card b") => params["card"] = json!("b"),
                    Some("card c") => params["card"] = json!("c"),
                    other => panic!("the source {other:?} is not a source of the cases"),
                }
                ids.push(run(&mut model, "core.notices.add", params));
            } else {
                // default: a close names the step whose notice it closes.
                let at = step["close"].as_u64().unwrap_or_default() as usize;
                model
                    .run(ModelCommand::NoticesClose, &json!({"id": ids[at]}))
                    .expect("core.notices.close");
                ids.push(Value::Null);
            }
        }
        let entries: Vec<Value> = model.notices_status()["entries"]
            .as_array()
            .expect("the entries of core.notices")
            .iter()
            .map(|entry| json!({"title": entry["title"], "count": entry["count"], "read": entry["read"]}))
            .collect();
        assert_eq!(Value::Array(entries), each["entries"], "{}", each["name"]);
        let toasts: Vec<Value> = model.toasts_status()["toasts"]
            .as_array()
            .expect("the toasts of core.toasts")
            .iter()
            .map(|toast| json!({"kind": toast["kind"], "title": toast["title"], "count": toast["count"], "remaining": toast["remaining"]}))
            .collect();
        assert_eq!(Value::Array(toasts), each["toasts"], "{}", each["name"]);
        // The status line of a card shows the title of its notice with its count, as the center does.
        let lines: Vec<Value> = ["a", "b", "c"]
            .into_iter()
            .filter_map(|card| {
                let (_, entry) = model.card_line(card)?;
                Some(json!({"card": card, "title": counted_title(&entry.title, entry.count)}))
            })
            .collect();
        assert_eq!(Value::Array(lines), each["lines"], "{}", each["name"]);
    }
}
