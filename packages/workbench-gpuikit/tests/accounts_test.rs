//! The accounts of a plugin that declares `accounts` ([accounts](../../../docs/spec/plugins.md#accounts)): the status `core.accounts`
//! reports the records of the plugin key `accounts` with the state that the `status` program read while the settings tab shows the
//! agents page, and the commands of the account list add, remove, log in, cancel a login and log out through the host calls of the
//! homes, the account runs and the plugin data.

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
    binder::{Binder, Element, Press},
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// Host is the store and the programs of the host of a test: the stored records of the plugin agent, the kind of each home of the
/// shared root, the
/// exit status of logout, whether the status program fails, each call of the window in order but `log` and `exposureReply`, the error
/// records that the window wrote through `log`, and the replies of the window to exposure requests.
#[derive(Default)]
struct Host {
    records: Option<Value>,
    homes: BTreeMap<String, String>,
    logout: i64,
    status_fails: bool,
    calls: Vec<String>,
    logged: Vec<Value>,
    replies: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// manifest is the plugin agent, which declares the kinds claude and codex and the programs of its accounts.
fn manifest() -> Value {
    let program = |name: &str| json!({"program": format!("plugin:bin/{name}"), "args": [{"pattern": "[a-z-]+"}, {"pattern": ".+"}]});
    json!({
        "id": "agent", "name": "Agent", "mark": "A", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "accounts": {
            "kinds": [{"value": "claude", "label": "Claude"}, {"value": "codex", "label": "Codex"}],
            "programs": {"status": "status", "login": "login", "logout": "logout"},
        },
        "programs": {"status": program("status"), "login": program("login"), "logout": program("logout")},
        "data": {"accounts": {"scope": "plugin", "default": [], "schema": {"type": "array"}}},
    })
}

/// snapshot is the workspace snapshot of host.
fn snapshot(host: &Host) -> Value {
    let data = match &host.records {
        Some(records) => json!({"agent": {"accounts": {"format": 1, "value": records}}}),
        None => json!({}),
    };
    json!({"projects": [], "common": {}, "pluginData": data})
}

/// answer answers the host call name with argument for host: the homes, the plugin data with its base, and the runs, whose status
/// program prints a login for the home it got and whose login program exits 0.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().expect("the host");
    if name == "log" {
        let events = argument["events"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        host.logged.extend(
            events
                .into_iter()
                .filter(|event| event["event"] == "workbench.record.error")
                .map(|event| event["fields"].clone()),
        );
        return Ok(Value::Null);
    }
    if name == "exposureReply" {
        let text = argument.as_str().ok_or("the reply is no text")?;
        host.replies
            .push(serde_json::from_str(text).map_err(|error| error.to_string())?);
        return Ok(Value::Null);
    }
    host.calls.push(match name {
        "accountRun" => format!(
            "accountRun {} {}",
            argument["name"].as_str().unwrap_or_default(),
            argument["args"]
        ),
        "workspace" => format!(
            "workspace {}",
            argument["kind"].as_str().unwrap_or_default()
        ),
        _ => format!("{name} {argument}"),
    });
    let reply = |code: i64, stdout: &str| json!({"code": code, "stdout": stdout, "stderr": "", "truncated": {"stdout": false, "stderr": false}});
    match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "accountHomes" => Ok(json!({"folder": "/data/accounts/agent"})),
        // A home of the same kind is reused, and a home of another kind refuses the add with its kind, as the host answers.
        "accountHomeCreate" => {
            let id = argument["id"].as_str().unwrap_or_default().to_string();
            let kind = argument["kind"].as_str().unwrap_or_default().to_string();
            match host.homes.get(&id) {
                Some(held) if *held != kind => Err(format!(
                    "the home of account {id} holds an account of kind {held}"
                )),
                _ => {
                    host.homes.insert(id, kind);
                    Ok(Value::Null)
                }
            }
        }
        "workspace" if argument["kind"] == "snapshot" => Ok(snapshot(&host)),
        // The agents page reads the setup parts when it appears (8960b624db); this host holds none.
        "setupState" => Ok(json!({"parts": []})),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "workspace" if argument["kind"] == "pluginData" => {
            let stored = host.records.clone().unwrap_or(json!([]));
            if stored != argument["base"] {
                return Ok(json!(false));
            }
            host.records = Some(argument["entry"]["value"].clone());
            Ok(json!(true))
        }
        "accountRun" => match argument["name"].as_str() {
            Some("status") if host.status_fails => Ok(
                json!({"code": 2, "stdout": "", "stderr": "auth: no token\n",
                "truncated": {"stdout": false, "stderr": false}}),
            ),
            Some("status") => Ok(reply(
                0,
                r#"{"login": true, "source": null, "until": "2026-12-31T10:00Z", "usage": [{"label": "5h", "used": 12, "resets": null}]}"#,
            )),
            Some("logout") => {
                let code = host.logout;
                Ok(reply(code, ""))
            }
            _ => Ok(reply(0, "")),
        },
        _ => Ok(loaded_plugins::answer(name, &["agent"]).unwrap_or(Value::Null)),
    }
}

/// open opens a window of 1200 by 800 whose model loads the plugin agent and whose host is host, reads the snapshot and draws a frame.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, _, cx) = opened(app, host);
    (shell, cx)
}

/// opened opens the window of open and returns it with the binder of its elements.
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
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    (shell, drawn, cx)
}

/// elements returns the elements of name in the last frame that the frame lays out.
fn elements(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .collect()
}

/// add_press returns the press of the button Add of the row New account, None while it is disabled.
fn add_press(binder: &Binder) -> Option<Press> {
    let adds = elements(binder, "core.settings-tab.account-add");
    assert_eq!(adds.len(), 1, "the agents page draws one button 추가");
    adds[0].press.clone()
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

/// request sends the exposure request command.run id of command with params, runs the window until it rests and returns the result or
/// the error message of its reply.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    id: u64,
    (command, params): (&str, Value),
) -> Result<Value, String> {
    let request = json!({"id": id, "method": "command.run", "params": {"name": command, "params": params, "caller": {"kind": "core"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(cx);
    redraw(cx);
    let reply = host
        .lock()
        .expect("the host")
        .replies
        .iter()
        .find(|reply| reply["id"] == json!(id))
        .cloned()
        .unwrap_or_else(|| panic!("no reply to the request {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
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
    run(
        shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "agents"}),
    );
}

/// read is the state that the status program of the test prints.
fn read(id: &str, kind: &str) -> Value {
    json!({"id": id, "kind": kind, "provider": null, "key": null, "models": null, "login": true, "source": null, "until": "2026-12-31T10:00Z",
        "usage": [{"label": "5h", "used": 12, "resets": null}], "running": false, "error": null})
}

#[test]
fn the_status_reports_the_accounts_while_the_agents_page_shows_and_reads_them_when_it_appears() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([{"id": "work", "kind": "claude"}]));
    let (shell, cx) = open(&mut app, host.clone());
    assert_eq!(
        status(&shell, cx),
        Value::Null,
        "the status is null while the agents page does not show"
    );
    agents(&shell, cx);
    assert_eq!(
        status(&shell, cx),
        json!({"plugins": [{"plugin": "agent", "accounts": [read("work", "claude")]}]})
    );
    let runs: Vec<String> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|call| call.starts_with("accountRun"))
        .cloned()
        .collect();
    assert_eq!(
        runs,
        [r#"accountRun status ["claude","/data/accounts/agent/work"]"#]
    );
}

/// A login that changes in a terminal sends no event, so the window reads the state of each account again when it becomes the key
/// window while the agents page shows, and runs no program while the page does not show.
#[test]
fn the_key_window_reads_the_accounts_again_while_the_agents_page_shows() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([{"id": "work", "kind": "claude"}]));
    let (shell, cx) = open(&mut app, host.clone());
    let runs = |host: &Shared| {
        host.lock()
            .expect("the host")
            .calls
            .iter()
            .filter(|call| call.starts_with("accountRun"))
            .count()
    };
    let active = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
        redraw(cx);
    };
    active(cx);
    assert_eq!(
        runs(&host),
        0,
        "no status run while the agents page does not show"
    );
    agents(&shell, cx);
    assert_eq!(runs(&host), 1);
    active(cx);
    assert_eq!(runs(&host), 2, "the key window reads the state again");
    assert_eq!(
        status(&shell, cx),
        json!({"plugins": [{"plugin": "agent", "accounts": [read("work", "claude")]}]})
    );
}

/// The kinds of the homes that another application created in the shared root.
fn homes_of(kinds: &[(&str, &str)]) -> BTreeMap<String, String> {
    kinds
        .iter()
        .map(|(id, kind)| (id.to_string(), kind.to_string()))
        .collect()
}

#[test]
fn an_add_creates_or_reuses_the_home_stores_the_record_and_reads_the_state() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").homes = homes_of(&[("kept", "codex")]);
    let (shell, cx) = open(&mut app, host.clone());
    agents(&shell, cx);
    let add = |id: &str, kind: &str| json!({"plugin": "agent", "id": id, "kind": kind});
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("Work", "claude")),
        ["settings agent: 소문자, 숫자, _ - 만 쓸 수 있다."]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("work", "gemini")),
        ["settings agent: account kind gemini is not declared by agent"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("kept", "claude")),
        ["settings agent: the home of account kept holds an account of kind codex"],
        "a home of another kind refuses the add with its kind"
    );
    assert_eq!(
        run(
            &shell,
            cx,
            "core.accounts.add",
            json!({"plugin": "plain", "id": "work", "kind": "claude"})
        ),
        ["settings plain: plugin plain declares no accounts"]
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("work", "codex")),
        Vec::<String>::new()
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "work", "kind": "codex"}]))
    );
    assert_eq!(
        host.lock().expect("the host").homes,
        homes_of(&[("kept", "codex"), ("work", "codex")])
    );
    assert_eq!(
        status(&shell, cx)["plugins"][0]["accounts"],
        json!([read("work", "codex")])
    );
    // The home of the same kind that another application created is reused, so the account reads the login of that home.
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("kept", "codex")),
        Vec::<String>::new()
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "work", "kind": "codex"}, {"id": "kept", "kind": "codex"}]))
    );
    let calls = host.lock().expect("the host").calls.clone();
    assert!(
        calls.contains(&r#"accountRun status ["codex","/data/accounts/agent/kept"]"#.to_string()),
        "the reused home was not read: {calls:?}"
    );
    assert!(
        calls.contains(
            &r#"accountHomes {"plugin":"agent","accounts":[{"id":"work","kind":"codex"}]}"#
                .to_string()
        ),
        "the homes were read without the records: {calls:?}"
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.add", add("work", "claude")),
        ["settings agent: 이미 있는 식별자다."]
    );
}

/// account_plugins lists only the plugins that declare accounts, and each of them reads its declaration and its row New account,
/// which the region settings-accounts of the settings tab relies on.
#[test]
fn every_plugin_of_account_plugins_reads_its_declaration_and_its_row_new_account() {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let plain = json!({"id": "plain", "name": "Plain", "mark": "P", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    let model =
        Model::declared("main", &environment, &[manifest(), plain]).expect("the declared model");
    assert_eq!(model.account_plugins(), ["agent"]);
    for plugin in model.account_plugins() {
        let declared = model.account_plugin(&plugin).expect("the declaration of the accounts");
        assert!(!declared.kinds.is_empty(), "the row New account starts with the first kind");
    }
    assert_eq!(
        model.account_plugin("plain").err().as_deref(),
        Some("plugin plain declares no accounts")
    );
}

#[test]
fn a_removal_runs_logout_first_and_keeps_the_account_when_it_fails() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    {
        let mut host = host.lock().expect("the host");
        host.records =
            Some(json!([{"id": "work", "kind": "claude"}, {"id": "home", "kind": "codex"}]));
        host.homes = homes_of(&[("home", "codex"), ("work", "claude")]);
        host.logout = 1;
    }
    let (shell, cx) = open(&mut app, host.clone());
    agents(&shell, cx);
    let account = json!({"plugin": "agent", "id": "work"});
    assert_eq!(
        run(&shell, cx, "core.accounts.remove", account.clone()),
        ["settings agent: account work: logout exited with 1"]
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "work", "kind": "claude"}, {"id": "home", "kind": "codex"}])),
        "a failed logout keeps the record"
    );
    host.lock().expect("the host").logout = 0;
    assert_eq!(
        run(&shell, cx, "core.accounts.remove", account.clone()),
        Vec::<String>::new()
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "home", "kind": "codex"}]))
    );
    // The home stays, because another application may still use it; the host has no call that removes a home.
    assert_eq!(
        host.lock().expect("the host").homes,
        homes_of(&[("home", "codex"), ("work", "claude")])
    );
    assert!(
        host.lock()
            .expect("the host")
            .calls
            .contains(&r#"accountRun logout ["claude","/data/accounts/agent/work"]"#.to_string())
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.logout", account),
        ["settings agent: account work is not defined"]
    );
}

#[test]
fn a_login_runs_its_program_and_reads_the_state_after_it_exits() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([{"id": "work", "kind": "claude"}]));
    let (shell, cx) = open(&mut app, host.clone());
    agents(&shell, cx);
    let account = json!({"plugin": "agent", "id": "work"});
    assert_eq!(
        run(&shell, cx, "core.accounts.login-cancel", account.clone()),
        ["settings agent: no login of account work is running"]
    );
    host.lock().expect("the host").calls.clear();
    assert_eq!(
        run(&shell, cx, "core.accounts.login", account.clone()),
        Vec::<String>::new()
    );
    let runs: Vec<String> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|call| call.starts_with("accountRun"))
        .cloned()
        .collect();
    assert_eq!(
        runs,
        [
            r#"accountRun login ["claude","/data/accounts/agent/work"]"#,
            r#"accountRun status ["claude","/data/accounts/agent/work"]"#,
        ]
    );
    assert_eq!(
        status(&shell, cx)["plugins"][0]["accounts"][0]["running"],
        false,
        "the login ended at its exit"
    );
    assert_eq!(
        run(&shell, cx, "core.accounts.logout", account),
        Vec::<String>::new()
    );
}

#[test]
fn a_status_program_that_prints_another_form_is_the_error_of_its_row() {
    let reply = |stdout: &str, code: i64| json!({"code": code, "stdout": stdout, "stderr": "auth: no token\n", "truncated": {"stdout": false, "stderr": false}});
    use soksak_workbench_gpuikit::accounts::read_status;
    assert_eq!(
        read_status(&reply("", 2)),
        Err("exited with 2: auth: no token".to_string())
    );
    assert_eq!(
        read_status(&reply("[]", 0)),
        Err("printed no object {login, source, until, usage}".to_string())
    );
    assert_eq!(
        read_status(&reply(
            r#"{"login": 1, "source": null, "until": null, "usage": []}"#,
            0
        )),
        Err("printed a login that is not true, false or null".to_string())
    );
    assert_eq!(
        read_status(&reply(
            r#"{"login": null, "source": null, "until": "tomorrow", "usage": []}"#,
            0
        )),
        Err("printed an until that is not an ISO 8601 text or null".to_string())
    );
    assert_eq!(
        read_status(&reply(
            r#"{"login": false, "source": null, "until": null, "usage": [{"label": "5h", "used": 101, "resets": null}]}"#,
            0
        )),
        Err("printed usage 0 with a used that is not a number from 0 to 100".to_string())
    );
    assert_eq!(
        read_status(&reply(
            r#"{"login": false, "source": "env", "until": "2026-12-31T10:00:30.5+09:00", "usage": []}"#,
            0
        )),
        Ok(
            json!({"login": false, "source": "env", "until": "2026-12-31T10:00:30.5+09:00", "usage": []})
        )
    );
}

#[test]
fn an_until_is_an_instant_of_the_calendar_in_iso_8601() {
    use soksak_workbench_gpuikit::accounts::read_status;
    let until = |text: &str| {
        let stdout = json!({"login": true, "source": null, "until": text, "usage": []}).to_string();
        read_status(&json!({"code": 0, "stdout": stdout, "stderr": "", "truncated": {"stdout": false, "stderr": false}}))
            .map(|state| state["until"].clone())
    };
    let refused = Err("printed an until that is not an ISO 8601 text or null".to_string());
    for text in [
        "2026-12-31T10:00Z",
        "2026-12-31T10:00:30-05:30",
        "2026-12-31T10:00:30.123456789123Z",
        "2028-02-29T23:59Z",
    ] {
        assert_eq!(until(text), Ok(json!(text)), "{text} names an instant");
    }
    for text in [
        "2026-02-29T10:00Z",
        "2026-12-31T24:00Z",
        "2026-12-31T10:60Z",
        "2026-12-31T10:00+24:00",
        "2026-12-31T10Z",
        "2026-12-31T10:00123Z",
        "2026-12-31T10:00.5Z",
        "2026-12-31 10:00Z",
        "2026-12-31T10:00",
        "2026-12-31T10:00Z[Asia/Seoul]",
    ] {
        assert_eq!(until(text), refused, "{text} names no instant");
    }
}

/// A failed status run is the error of its row, which the application log records once when it appears, as
/// `error: account:<plugin>:<id>: <text>`, with no toast; the same failure again records nothing, and a failure after a read state
/// appears again.
#[test]
fn a_failed_status_run_records_its_row_error_once_when_it_appears() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    {
        let mut held = host.lock().expect("the host");
        held.records = Some(json!([{"id": "work", "kind": "claude"}]));
        held.status_fails = true;
    }
    let (shell, cx) = open(&mut app, host.clone());
    let active = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
        redraw(cx);
    };
    let logged = |host: &Shared| host.lock().expect("the host").logged.clone();
    let error = "account work: status exited with 2: auth: no token";
    let record = json!({"where": "account:agent:work", "text": error});
    agents(&shell, cx);
    assert_eq!(
        status(&shell, cx)["plugins"][0]["accounts"][0]["error"],
        error
    );
    assert_eq!(logged(&host), std::slice::from_ref(&record));
    active(cx);
    assert_eq!(
        logged(&host),
        std::slice::from_ref(&record),
        "the same failure records nothing"
    );
    host.lock().expect("the host").status_fails = false;
    active(cx);
    assert_eq!(
        status(&shell, cx)["plugins"][0]["accounts"][0]["error"],
        Value::Null
    );
    host.lock().expect("the host").status_fails = true;
    active(cx);
    assert_eq!(logged(&host), [record.clone(), record]);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().failures.len()),
        0,
        "the row error shows no toast"
    );
}

/// The agents page draws one AccountList for the plugin, whose rows draw the accounts and whose row New account keeps the typed identifier
/// and the chosen kind through their field commands, enables Add only for an identifier of the form that no record holds, and clears
/// the identifier after a finished add and on another page ([agents](../../../docs/spec/settings.md#agents)).
#[test]
fn the_agents_page_draws_the_accounts_and_the_row_new_account_of_the_plugin() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([{"id": "work", "kind": "claude"}]));
    let (shell, binder, cx) = opened(&mut app, host.clone());
    agents(&shell, cx);
    let count = |name: &str| elements(&binder, name).len();
    assert_eq!(count("core.settings-tab.account"), 1);
    assert_eq!(count("core.settings-tab.account-state"), 1);
    assert_eq!(count("core.settings-tab.account-logout"), 1);
    assert_eq!(count("core.settings-tab.account-remove"), 1);
    assert_eq!(count("core.settings-tab.account-id"), 1);
    assert_eq!(count("core.settings-tab.account-kind"), 1);
    assert!(
        add_press(&binder).is_none(),
        "추가 is disabled while the identifier is empty"
    );
    let id = |id: &str| json!({"plugin": "agent", "id": id});
    assert_eq!(
        run(&shell, cx, "core.settings-tab.account-id", id("Work")),
        Vec::<String>::new()
    );
    assert!(
        add_press(&binder).is_none(),
        "추가 is disabled for an identifier outside the form"
    );
    assert_eq!(count("core.settings-tab.text-error"), 1);
    run(&shell, cx, "core.settings-tab.account-id", id("work"));
    assert!(
        add_press(&binder).is_none(),
        "추가 is disabled for a held identifier"
    );
    assert_eq!(count("core.settings-tab.text-error"), 1);
    run(&shell, cx, "core.settings-tab.account-id", id("home"));
    assert_eq!(count("core.settings-tab.text-error"), 0);
    assert_eq!(
        run(
            &shell,
            cx,
            "core.settings-tab.account-kind",
            json!({"plugin": "agent", "kind": "gemini"})
        ),
        ["core.settings-tab.account-kind: account kind gemini is not declared by agent"]
    );
    run(
        &shell,
        cx,
        "core.settings-tab.account-kind",
        json!({"plugin": "agent", "kind": "codex"}),
    );
    let press = add_press(&binder).expect("추가 is enabled for a new identifier of the form");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "work", "kind": "claude"}, {"id": "home", "kind": "codex"}]))
    );
    assert_eq!(count("core.settings-tab.account"), 2);
    assert!(
        add_press(&binder).is_none(),
        "a finished add clears the identifier"
    );
    run(&shell, cx, "core.settings-tab.account-id", id("next"));
    assert!(add_press(&binder).is_some());
    run(&shell, cx, "core.settings-tab.nav", json!({"page": "look"}));
    run(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "agents"}),
    );
    assert!(
        add_press(&binder).is_none(),
        "another page clears the identifier"
    );
}

/// The page of a plugin that declares accounts shows the group Accounts with the account list of the plugin above its settings, reads the
/// state of its accounts when it appears and when the window becomes the key window, and holds the status core.accounts while it
/// shows ([accounts](../../../docs/spec/plugins.md#accounts)).
#[test]
fn the_plugin_page_shows_the_accounts_of_its_plugin_and_reads_them_when_it_appears() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").records = Some(json!([{"id": "work", "kind": "claude"}]));
    let (shell, binder, cx) = opened(&mut app, host.clone());
    let runs = |host: &Shared| {
        host.lock()
            .expect("the host")
            .calls
            .iter()
            .filter(|call| call.starts_with("accountRun"))
            .count()
    };
    run(&shell, cx, "core.settings.open", json!({}));
    run(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "agent"}),
    );
    assert_eq!(
        runs(&host),
        1,
        "the plugin page reads its accounts when it appears"
    );
    assert_eq!(
        status(&shell, cx),
        json!({"plugins": [{"plugin": "agent", "accounts": [read("work", "claude")]}]})
    );
    let count = |name: &str| elements(&binder, name).len();
    assert_eq!(count("core.settings-tab.account"), 1);
    assert_eq!(count("core.settings-tab.account-id"), 1);
    assert!(add_press(&binder).is_none());
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
    redraw(cx);
    assert_eq!(runs(&host), 2, "the key window reads the accounts again");
    assert_eq!(
        run(&shell, cx, "core.settings-tab.back", json!({})),
        Vec::<String>::new()
    );
    assert_eq!(status(&shell, cx), Value::Null);
    assert_eq!(count("core.settings-tab.account"), 0);
}

/// A request of core.accounts.add answers `{id}` of the added account once the account is stored, and a refused or failed add answers
/// the error that the window shows at the place `settings <plugin>` ([accounts](../../../docs/spec/plugins.md#accounts)).
#[test]
fn a_request_of_an_add_answers_the_id_or_the_error_at_the_place_of_the_plugin() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").homes = homes_of(&[("kept", "codex")]);
    let (shell, cx) = open(&mut app, host.clone());
    agents(&shell, cx);
    let add = |id: &str| {
        (
            "core.accounts.add",
            json!({"plugin": "agent", "id": id, "kind": "claude"}),
        )
    };
    assert_eq!(
        request(&shell, cx, &host, 1, add("work")),
        Ok(json!({"id": "work"}))
    );
    assert_eq!(
        host.lock().expect("the host").records,
        Some(json!([{"id": "work", "kind": "claude"}]))
    );
    assert_eq!(
        request(&shell, cx, &host, 2, add("Work")),
        Err("소문자, 숫자, _ - 만 쓸 수 있다.".to_string())
    );
    assert_eq!(
        request(&shell, cx, &host, 3, add("kept")),
        Err("the home of account kept holds an account of kind codex".to_string()),
        "a home of another kind refuses its identifier in the host calls"
    );
    let shown: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    assert_eq!(
        shown,
        [
            "settings agent: 소문자, 숫자, _ - 만 쓸 수 있다.",
            "settings agent: the home of account kept holds an account of kind codex"
        ]
    );
}

/// The identifier of the row New account around an add, the shared cases `docs/spec/cases/account-add-draft.json`
/// ([accounts](../../../docs/spec/plugins.md#accounts)): the field reports the identifier, the Add button runs the add, a finished add empties
/// the identifier, so the row shows no error line for the record that it stored, and a refused add keeps the identifier.
#[test]
fn the_identifier_of_the_row_new_account_around_an_add_follows_the_shared_cases() {
    let path = format!(
        "{}/../../docs/spec/cases/account-add-draft.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the shared cases"))
            .expect("the JSON of the cases");
    let texts = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .expect("a list")
            .iter()
            .map(|item| item.as_str().expect("a text").to_string())
            .collect()
    };
    for item in file["cases"].as_array().expect("the cases") {
        let name = item["name"].as_str().expect("the name");
        let id = item["id"].as_str().expect("the identifier");
        let mut app = TestAppContext::single();
        let host = Shared::default();
        {
            let mut held = host.lock().expect("the host");
            held.records = Some(Value::Array(
                texts(&item["records"])
                    .iter()
                    .map(|id| json!({"id": id, "kind": "claude"}))
                    .collect(),
            ));
            held.homes = item["homes"]
                .as_array()
                .expect("the homes")
                .iter()
                .map(|home| {
                    (
                        home["id"]
                            .as_str()
                            .expect("the identifier of a home")
                            .to_string(),
                        home["kind"]
                            .as_str()
                            .expect("the kind of a home")
                            .to_string(),
                    )
                })
                .collect();
        }
        let (shell, binder, cx) = opened(&mut app, host.clone());
        agents(&shell, cx);
        run(
            &shell,
            cx,
            "core.settings-tab.account-kind",
            json!({"plugin": "agent", "kind": item["kind"]}),
        );
        run(
            &shell,
            cx,
            "core.settings-tab.account-id",
            json!({"plugin": "agent", "id": id}),
        );
        let press = add_press(&binder).unwrap_or_else(|| panic!("{name}: 추가 is disabled"));
        cx.update(|window, cx| press(window, cx));
        redraw(cx);
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
        redraw(cx);
        let stored: Vec<String> = host
            .lock()
            .expect("the host")
            .records
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|record| record["id"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(stored, texts(&item["stored"]), "{name}: the records");
        let identifier = cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .accounts
                .new
                .get("agent")
                .map(|fields| fields.id.clone())
                .unwrap_or_default()
        });
        assert_eq!(
            identifier,
            item["identifier"].as_str().unwrap(),
            "{name}: the identifier"
        );
        if item["errors"].is_array() {
            assert_eq!(
                elements(&binder, "core.settings-tab.text-error").len(),
                texts(&item["errors"]).len(),
                "{name}: the error lines of the identifier"
            );
        }
    }
}
