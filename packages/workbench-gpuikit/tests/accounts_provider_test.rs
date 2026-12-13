//! The accounts of the custom providers of a plugin ([custom providers](../../../docs/spec/plugins.md#custom-providers),
//! [model mapping](../../../docs/spec/plugins.md#model-mapping)): an account of a provider holds its model mapping in its record and its
//! key in the keychain through the host calls `accountKeySet`, `accountKeyGet` and `accountKeyDelete`, runs no account program, shows
//! the key state in the status `core.accounts`, and the commands key-set, key-clear, model-add, model-set and model-remove change the
//! key and the rows. The keys of the tests are fake.

#[path = "support/loaded_plugins.rs"]
mod loaded_plugins;
#[path = "support/roles.rs"]
mod roles;

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// KEY is the fake key of the tests, which no record, status, call event or error may hold.
const KEY: &str = "fake-key-0000";

/// Host is the store and the keychain of the host of a test: the stored records of the plugin agent, the kind of each home, the stored
/// key of each account by its keychain item `<plugin>/account/<id>`, and each call of the window in order but `log`, with its argument.
#[derive(Default)]
struct Host {
    records: Option<Value>,
    homes: BTreeMap<String, String>,
    keys: BTreeMap<String, String>,
    calls: Vec<(String, Value)>,
    logged: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// manifest is the plugin agent, which declares the kinds claude and codex, the providers mesh-claude, with a first mapping, and
/// mesh-codex, without one, and the programs of its accounts.
fn manifest() -> Value {
    let program = |name: &str| json!({"program": format!("plugin:bin/{name}"), "args": [{"pattern": "[a-z-]+"}, {"pattern": ".+"}]});
    json!({
        "id": "agent", "name": "Agent", "mark": "A", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "accounts": {
            "kinds": [{"value": "claude", "label": "Claude"}, {"value": "codex", "label": "Codex"}],
            "programs": {"status": "status", "login": "login", "logout": "logout"},
            "providers": [
                {"id": "mesh-claude", "label": "AI Mesh (Claude Code)", "interface": "claude", "base": "https://gateway.example",
                    "models": [{"alias": "haiku", "model": "claude-haiku-4.5"}]},
                {"id": "mesh-codex", "label": "AI Mesh (Codex)", "interface": "codex", "base": "https://gateway.example"},
            ],
        },
        "programs": {"status": program("status"), "login": program("login"), "logout": program("logout")},
        "data": {"accounts": {"scope": "plugin", "default": [], "schema": {"type": "array"}}},
    })
}

/// answer answers the host call name with argument for host: the homes, the plugin data with its base, the keychain of the account
/// keys and the status program of an account of a kind, which prints a login.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().expect("the host");
    if name == "log" {
        let events = argument["events"].as_array().cloned().unwrap_or_default();
        host.logged.extend(events);
        return Ok(Value::Null);
    }
    host.calls.push((name.to_string(), argument.clone()));
    let item = || {
        format!(
            "{}/account/{}",
            argument["plugin"].as_str().unwrap_or_default(),
            argument["id"].as_str().unwrap_or_default()
        )
    };
    match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "setupState" => Ok(json!({"parts": []})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "accountHomes" => Ok(json!({"folder": "/data/accounts/agent"})),
        "accountHomeCreate" => {
            let id = argument["id"].as_str().unwrap_or_default().to_string();
            let kind = argument["kind"].as_str().unwrap_or_default().to_string();
            host.homes.insert(id, kind);
            Ok(Value::Null)
        }
        "accountKeySet" => {
            let value = argument["value"].as_str().unwrap_or_default().to_string();
            host.keys.insert(item(), value);
            Ok(Value::Null)
        }
        "accountKeyGet" => Ok(match host.keys.get(&item()) {
            Some(value) => json!({"found": true, "value": value}),
            None => json!({"found": false, "value": ""}),
        }),
        "accountKeyDelete" => {
            host.keys.remove(&item());
            Ok(Value::Null)
        }
        "workspace" if argument["kind"] == "snapshot" => {
            let data = match &host.records {
                Some(records) => json!({"agent": {"accounts": {"format": 1, "value": records}}}),
                None => json!({}),
            };
            Ok(json!({"projects": [], "common": {}, "pluginData": data}))
        }
        "workspace" if argument["kind"] == "pluginData" => {
            let stored = host.records.clone().unwrap_or(json!([]));
            if stored != argument["base"] {
                return Ok(json!(false));
            }
            host.records = Some(argument["entry"]["value"].clone());
            Ok(json!(true))
        }
        "accountRun" => Ok(json!({"code": 0, "stderr": "", "truncated": {"stdout": false, "stderr": false},
            "stdout": r#"{"login": true, "source": null, "until": null, "usage": []}"#})),
        _ => Ok(loaded_plugins::answer(name, &["agent"]).unwrap_or(Value::Null)),
    }
}

/// opened opens a window of 1200 by 2000 whose model loads the plugin agent and whose host is host, reads the snapshot and draws a
/// frame, and returns it with the binder of its elements.
fn opened(
    app: &mut TestAppContext,
    host: Shared,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "agent", "title": "Agent"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &[manifest()]).expect("the declared model");
    loaded_plugins::release(&mut model);
    let binder = Rc::new(Binder::default());
    let drawn = binder.clone();
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(2000.)));
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    (shell, drawn, cx)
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

/// run runs command with params as a press does, rereads the snapshot as the host asks after a write, and returns the errors that the
/// window shows after it.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Vec<String> {
    let before = cx.update(|_, cx| shell.read(cx).model().failures.len());
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
    redraw(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    cx.update(|_, cx| {
        shell.read(cx).model().failures[before..]
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// status reads the status core.accounts.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.accounts"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.accounts: {refusal:?}"))
}

/// agents shows the agents page of the settings tab.
fn agents(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    run(shell, cx, "core.settings.open", json!({}));
    run(shell, cx, "core.settings-tab.nav", json!({"page": "agents"}));
}

/// names returns the names of the host calls of host in their order, without the reads of the window that every test makes.
fn names(host: &Shared) -> Vec<String> {
    host.lock()
        .expect("the host")
        .calls
        .iter()
        .map(|(name, _)| name.clone())
        .filter(|name| name.starts_with("account"))
        .collect()
}

/// elements returns the elements of name in the last frame that the frame lays out.
fn elements(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .collect()
}

/// held returns whether a record, an event that the window logged or the status holds the key.
fn held(host: &Shared, status: &Value) -> bool {
    let host = host.lock().expect("the host");
    let records = serde_json::to_string(&host.records).expect("the records");
    let logged = serde_json::to_string(&host.logged).expect("the events");
    records.contains(KEY) || logged.contains(KEY) || status.to_string().contains(KEY)
}

/// The status of a provider account names its provider, its key state from accountKeyGet and its mapping with the error of each row,
/// and an account of a kind holds null for each; no account program runs for the provider account.
#[test]
fn the_status_reports_the_provider_key_and_models_and_runs_no_program_for_a_provider() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([
        {"id": "mesh", "kind": "mesh-claude", "models": [{"alias": "haiku", "model": "claude-haiku-4.5"}, {"alias": "", "model": "m"}]},
        {"id": "work", "kind": "claude"},
    ]));
    let (shell, _, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    let accounts = status(&shell, cx)["plugins"][0]["accounts"].clone();
    assert_eq!(
        accounts[0],
        json!({"id": "mesh", "kind": "mesh-claude", "provider": "mesh-claude", "key": "unset",
            "models": [{"alias": "haiku", "model": "claude-haiku-4.5", "error": null}, {"alias": "", "model": "m", "error": "별칭을 입력한다."}],
            "login": null, "source": null, "until": null, "usage": [], "running": false, "error": null})
    );
    assert_eq!(
        (&accounts[1]["provider"], &accounts[1]["key"], &accounts[1]["models"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    let runs: Vec<Value> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, _)| name == "accountRun")
        .map(|(_, argument)| argument["args"].clone())
        .collect();
    assert_eq!(runs, [json!(["claude", "/data/accounts/agent/work"])]);
    assert_eq!(
        names(&host).iter().filter(|name| *name == "accountKeyGet").count(),
        1,
        "the page reads the key state of the provider account when it shows"
    );
}

/// model-add appends an empty row, model-set replaces row n, model-remove deletes row n, and the errors of the rows follow the spec:
/// an empty alias, a repeated alias, a claude alias outside the four and an empty model.
#[test]
fn the_model_commands_change_the_rows_and_each_row_shows_its_error() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records =
        Some(json!([{"id": "mesh", "kind": "mesh-claude", "models": []}, {"id": "work", "kind": "claude"}]));
    let (shell, _, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    let own = json!({"plugin": "agent", "id": "mesh"});
    let rows = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        status(shell, cx)["plugins"][0]["accounts"][0]["models"].clone()
    };
    let set = |row: u64, alias: &str, model: &str| {
        json!({"plugin": "agent", "id": "mesh", "row": row, "alias": alias, "model": model})
    };
    assert_eq!(run(&shell, cx, "core.accounts.model-add", own.clone()), Vec::<String>::new());
    assert_eq!(rows(&shell, cx), json!([{"alias": "", "model": "", "error": "별칭을 입력한다."}]));
    run(&shell, cx, "core.accounts.model-set", set(1, "haiku", ""));
    assert_eq!(rows(&shell, cx)[0]["error"], "모델을 입력한다.");
    run(&shell, cx, "core.accounts.model-set", set(1, "haiku", "claude-haiku-4.5"));
    run(&shell, cx, "core.accounts.model-add", own.clone());
    run(&shell, cx, "core.accounts.model-set", set(2, "haiku", "claude-sonnet-5"));
    run(&shell, cx, "core.accounts.model-add", own.clone());
    run(&shell, cx, "core.accounts.model-set", set(3, "gpt", "gpt-5"));
    let errors: Vec<Value> = rows(&shell, cx)
        .as_array()
        .expect("the rows")
        .iter()
        .map(|row| row["error"].clone())
        .collect();
    assert_eq!(
        errors,
        [json!(null), json!("이미 있는 별칭이다."), json!("opus, sonnet, haiku, fast 중 하나다.")]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.model-remove", json!({"plugin": "agent", "id": "mesh", "row": 2})),
        Vec::<String>::new()
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([
            {"id": "mesh", "kind": "mesh-claude", "models": [{"alias": "haiku", "model": "claude-haiku-4.5"}, {"alias": "gpt", "model": "gpt-5"}]},
            {"id": "work", "kind": "claude"},
        ]))
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.model-remove", json!({"plugin": "agent", "id": "mesh", "row": 3})),
        ["settings agent: account mesh has no models row 3"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.model-set", set(0, "opus", "m")),
        ["settings agent: account mesh has no models row 0"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.model-add", json!({"plugin": "agent", "id": "work"})),
        ["settings agent: account work has no model mapping"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.model-add", json!({"plugin": "agent", "id": "gone"})),
        ["settings agent: account gone is not defined"]
    );
}

/// key-set stores the key with accountKeySet and key-clear deletes it with accountKeyDelete, and the key state follows each change;
/// an account of a kind and an empty value are refused before the keychain.
#[test]
fn the_key_commands_store_and_clear_the_key_and_refuse_a_kind_and_an_empty_value() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records =
        Some(json!([{"id": "mesh", "kind": "mesh-codex", "models": []}, {"id": "work", "kind": "claude"}]));
    let (shell, _, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    let key = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        status(shell, cx)["plugins"][0]["accounts"][0]["key"].clone()
    };
    assert_eq!(key(&shell, cx), "unset");
    let before = names(&host).len();
    assert_eq!(
        run(&shell, cx, "core.accounts.key-set", json!({"plugin": "agent", "id": "work", "value": KEY})),
        ["settings agent: account work has no key, it logs in"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.key-set", json!({"plugin": "agent", "id": "mesh", "value": ""})),
        ["settings agent: the key of account mesh is empty"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.key-clear", json!({"plugin": "agent", "id": "work"})),
        ["settings agent: account work has no key, it logs in"]
    );
    assert_eq!(names(&host).len(), before, "a refused key command calls no host");
    assert_eq!(
        run(&shell, cx, "core.accounts.key-set", json!({"plugin": "agent", "id": "mesh", "value": KEY})),
        Vec::<String>::new()
    );
    assert_eq!(host.lock().expect("the host").keys.get("agent/account/mesh").map(String::as_str), Some(KEY));
    assert_eq!(key(&shell, cx), "set");
    assert_eq!(
        run(&shell, cx, "core.accounts.key-clear", json!({"plugin": "agent", "id": "mesh"})),
        Vec::<String>::new()
    );
    assert!(host.lock().expect("the host").keys.is_empty());
    assert_eq!(key(&shell, cx), "unset");
    let shown = status(&shell, cx);
    assert!(!held(&host, &shown), "a record, an event or the status holds the key");
}

/// An add of a provider account creates its home with the provider as its kind, appends the record with the models of the provider
/// and no key, then stores the key with accountKeySet, and runs no account program; a key for a kind is refused; a remove deletes the
/// record and then the key, and runs no logout.
#[test]
fn an_add_with_a_key_stores_the_key_after_the_record_and_a_remove_deletes_it() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, _, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    assert_eq!(
        run(&shell, cx, "core.accounts.add", json!({"plugin": "agent", "id": "c", "kind": "claude", "key": KEY})),
        ["settings agent: account kind claude takes no key"]
    );
    assert_eq!(names(&host), Vec::<String>::new(), "a refused add calls no host");
    assert_eq!(
        run(&shell, cx, "core.accounts.add", json!({"plugin": "agent", "id": "mesh", "kind": "mesh-claude", "key": KEY})),
        Vec::<String>::new()
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "mesh", "kind": "mesh-claude", "models": [{"alias": "haiku", "model": "claude-haiku-4.5"}]}]))
    );
    assert_eq!(host.lock().expect("the host").homes.get("mesh").map(String::as_str), Some("mesh-claude"));
    let order: Vec<String> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, argument)| name.starts_with("account") || argument["kind"] == "pluginData")
        .map(|(name, argument)| match name.as_str() {
            "workspace" => "pluginData".to_string(),
            _ => name.clone(),
        })
        .collect();
    assert_eq!(order, ["accountHomeCreate", "pluginData", "accountKeySet", "accountKeyGet"]);
    let shown = status(&shell, cx);
    assert_eq!(shown["plugins"][0]["accounts"][0]["key"], "set");
    assert!(!held(&host, &shown), "a record, an event or the status holds the key");
    assert_eq!(
        run(&shell, cx, "core.accounts.add", json!({"plugin": "agent", "id": "bare", "kind": "mesh-codex"})),
        Vec::<String>::new()
    );
    assert_eq!(status(&shell, cx)["plugins"][0]["accounts"][1]["key"], "unset");
    assert_eq!(status(&shell, cx)["plugins"][0]["accounts"][1]["models"], json!([]));
    let before = names(&host).len();
    assert_eq!(
        run(&shell, cx, "core.accounts.remove", json!({"plugin": "agent", "id": "mesh"})),
        Vec::<String>::new()
    );
    assert_eq!(names(&host)[before..], ["accountKeyDelete"]);
    assert!(host.lock().expect("the host").keys.is_empty());
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "bare", "kind": "mesh-codex", "models": []}]))
    );
    assert!(
        names(&host).iter().all(|name| name != "accountRun"),
        "no account program runs for a provider account"
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.login", json!({"plugin": "agent", "id": "bare"})),
        ["settings agent: account bare has no login, it holds a key"]
    );
}

/// The row of a provider account draws the key badge, the masked key field with the Set and Clear buttons, one model row per mapping row with
/// its alias, its model field and its remove button titled the remove label of row n, the error line under a row, and the add model button, and no button of a
/// login; the row New account draws the masked key field only while its select names a provider.
#[test]
fn the_row_of_a_provider_account_draws_the_key_and_the_model_rows() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([
        {"id": "mesh", "kind": "mesh-claude", "models": [{"alias": "haiku", "model": "claude-haiku-4.5"}, {"alias": "haiku", "model": "x"}]},
        {"id": "work", "kind": "claude"},
    ]));
    let (shell, binder, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    let count = |name: &str| elements(&binder, name).len();
    assert_eq!(count("core.settings-tab.account"), 2);
    assert_eq!(count("core.settings-tab.account-key"), 1);
    assert_eq!(count("core.settings-tab.account-key-set"), 1);
    assert_eq!(count("core.settings-tab.account-key-clear"), 1);
    assert_eq!(count("core.settings-tab.account-model"), 2);
    assert_eq!(count("core.settings-tab.account-model-alias"), 2);
    assert_eq!(count("core.settings-tab.account-model-name"), 2);
    assert_eq!(count("core.settings-tab.account-model-remove"), 2);
    assert_eq!(count("core.settings-tab.account-model-add"), 1);
    assert_eq!(count("core.settings-tab.account-logout"), 1, "only the kind account logs out");
    assert_eq!(count("core.settings-tab.account-new-key"), 0, "no key field while the select names a kind");
    let texts = |name: &str| -> Vec<String> {
        elements(&binder, name)
            .into_iter()
            .map(|element| element.facts.text.unwrap_or_default())
            .collect()
    };
    assert!(texts("core.settings-tab.account-state").iter().any(|text| text == "키 없음"));
    assert_eq!(texts("core.settings-tab.account-model-add"), ["모델"], "the plus is the icon of the button");
    // An icon-only button states its title as its accessible label, which the binder does not record as a text.
    let buttons: Vec<String> = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        gpui_kit::base::test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::Button))
            .filter_map(|snapshot| snapshot.label().map(str::to_string))
            .collect()
    });
    // The icon is the plus of the add button, so its text holds none (docs/spec/cases/account-model-add.json).
    let add_case: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/spec/cases/account-model-add.json"
        ))
        .expect("the shared case"),
    )
    .expect("the JSON of the case");
    let add_text = add_case["button"]["text"].as_str().expect("the text");
    assert!(
        buttons.iter().any(|label| label == add_text),
        "{add_text} is not among {buttons:?}"
    );
    for title in ["1번 줄 제거", "2번 줄 제거"] {
        assert!(buttons.iter().any(|label| label == title), "{title} is not among {buttons:?}");
    }
    assert!(
        texts("core.settings-tab.text-error").iter().any(|text| text.contains("이미 있는 별칭이다.")),
        "{:?}",
        texts("core.settings-tab.text-error")
    );
    let remove = elements(&binder, "core.settings-tab.account-model-remove")[1]
        .press
        .clone()
        .expect("the remove button of row 2 runs");
    cx.update(|window, cx| remove(window, cx));
    redraw(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    assert_eq!(count("core.settings-tab.account-model"), 1);
    let add = elements(&binder, "core.settings-tab.account-model-add")[0]
        .press
        .clone()
        .expect("the add button runs");
    cx.update(|window, cx| add(window, cx));
    redraw(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    assert_eq!(count("core.settings-tab.account-model"), 2);
    run(&shell, cx, "core.settings-tab.account-kind", json!({"plugin": "agent", "kind": "mesh-codex"}));
    assert_eq!(count("core.settings-tab.account-new-key"), 1, "the key field shows while the select names a provider");
}
