//! `core.url.open {url, target?}` opens a web address in a web plugin of the window of its caller, as a modal or a tab that its target
//! chooses ([opening an address](../../../docs/spec/cli.md#opening-an-address)): each target and each address of
//! `docs/spec/cases/url-open.json` and the limit `url.open` of `docs/spec/cases/text-lengths.json` through the command, the card of
//! the caller, and the refusals of the caller, the address, the target and the web plugin.

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// TAB is the tab of the card card-2 whose surface calls the command.
const TAB: &str = "tab-aaaaaa";

/// from_tab is the caller of the surface of TAB.
fn from_tab() -> Value {
    json!({"kind": "surface", "surface": TAB})
}

/// core is the caller core, which is no surface.
fn core() -> Value {
    json!({"kind": "core"})
}

/// manifest returns a plugin id whose tab takes the params url, with the categories categories and the presentations presentations.
fn manifest(id: &str, categories: &[&str], presentations: &[&str]) -> Value {
    json!({"id": id, "name": id, "mark": "W", "icon": r#"<path d="M2 2h12"/>"#, "categories": categories, "surface": {
        "composition": {"kind": "view", "page": "index.html"},
        "presentations": presentations,
        "params": {"type": "object", "properties": {"url": {"type": "string"}}},
    }})
}

/// model returns the window main whose plugins are notes, which is no web plugin, and web, the web plugins: browser declares the
/// presentation modal and plain does not. It shows the project p, whose space s1 holds the card card-2 with the tab TAB of notes beside
/// the card card-3, card-3 focused.
fn model(web: &[&str]) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let mut manifests = vec![manifest("notes", &[], &["tab"])];
    for id in web {
        let presentations: &[&str] = if *id == "browser" {
            &["tab", "modal"]
        } else {
            &["tab"]
        };
        manifests.push(manifest(id, &["web"], presentations));
    }
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let card = |id: &str, tab: &str| json!({"card": id, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "notes", "title": tab}]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"cut": "x", "kids": [
                    {"share": 0.5, "node": card("card-2", TAB)},
                    {"share": 0.5, "node": card("card-3", "tab-bbbbbb")},
                ]}},
                "leader": "card-2", "lastCard": 3, "focusedId": "card-3",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Window is a window of 1200 by 800 that shows a model, with the record of its host calls and the id of its next request.
struct Window<'a> {
    shell: Entity<Shell>,
    cx: &'a mut VisualTestContext,
    record: Record,
    next: u64,
}

/// open opens the window of model, whose host answers every call with null, and draws its frames.
fn open(app: &mut TestAppContext, model: Model) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "projectOpen" => Ok(json!({"local": true, "staged": false})),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    Window {
        shell,
        cx,
        record,
        next: 1,
    }
}

/// settle draws frames until the calls of the window have run.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
}

impl Window<'_> {
    /// open_url sends the request `command.run` of `core.url.open {url, target}` for caller, an empty target left out, draws the frames
    /// that follow it and returns the result of the reply or the message of its error.
    fn open_url(&mut self, caller: Value, url: &str, target: &str) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let mut params = json!({"url": url});
        if !target.is_empty() {
            params["target"] = json!(target);
        }
        let request = json!({"id": id, "method": "command.run", "params": {
            "name": "core.url.open", "params": params, "caller": caller,
        }});
        let shell = self.shell.clone();
        self.cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
        });
        settle(self.cx);
        let reply = self
            .record
            .lock()
            .expect("the record of the calls")
            .iter()
            .filter(|(name, _)| name == "exposureReply")
            .find_map(|(_, sent)| {
                let reply: Value = serde_json::from_str(sent.as_str()?).ok()?;
                (reply["id"] == json!(id)).then_some(reply)
            })
            .unwrap_or_else(|| panic!("core.url.open {url} {target:?} has no reply"));
        match reply.get("error") {
            Some(error) => Err(error["message"].as_str().unwrap_or_default().to_string()),
            None => Ok(reply["result"].clone()),
        }
    }

    /// modals returns the value of `core.modals`.
    fn modals(&mut self) -> Vec<Value> {
        let shell = self.shell.clone();
        let modals = self
            .cx
            .update(|_, cx| shell.read(cx).model().modals_status());
        modals.as_array().cloned().unwrap_or_default()
    }

    /// modal returns the entry of `core.modals` of the modal tab.
    fn modal(&mut self, tab: &Value) -> Value {
        self.modals()
            .into_iter()
            .find(|modal| &modal["tab"] == tab)
            .unwrap_or_else(|| panic!("the modal {tab} is not in core.modals"))
    }
}

/// read returns the JSON value of the case file name of `docs/spec/cases`.
fn read(name: &str) -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// refused is the refusal of the address url.
fn refused(url: &str) -> Result<Value, String> {
    Err(format!("{url} is not an http or https address"))
}

/// Each target of the shared cases opens at the place that its parse names, the card of the caller being card-2, or is refused with
/// `target <value>: <reason>`; each address is accepted or refused with the text of the cases, and the address of the limit
/// `url.open` holds its count of characters.
#[gpui_kit::test]
// contract: text-lengths.every-case, url-open.every-case
fn every_target_and_address_of_the_shared_cases_opens_as_the_specification_states(
    app: &mut TestAppContext,
) {
    let mut window = open(app, model(&["browser"]));
    let cases = read("url-open.json");
    for (at, case) in cases["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .enumerate()
    {
        // default: each case names its target.
        let target = case["target"].as_str().unwrap_or_default();
        let url = format!("https://a.test/target-{at}");
        let answer = window.open_url(from_tab(), &url, target);
        if let Some(reason) = case["refused"].as_str() {
            assert_eq!(
                answer,
                Err(format!("target {target}: {reason}")),
                "target {target:?}"
            );
            continue;
        }
        let answer = answer.unwrap_or_else(|error| panic!("target {target:?}: {error}"));
        let parsed = &case["parsed"];
        let card = match parsed["place"]["card"].as_str() {
            Some("caller") => "card-2",
            Some(card) => card,
            None => panic!("target {target:?} parses to no card"),
        };
        let side = &parsed["place"]["side"];
        assert_eq!(answer["target"], parsed["where"], "target {target:?}");
        assert_eq!(answer["plugin"], json!("browser"), "target {target:?}");
        if parsed["where"] == "modal" {
            assert_eq!(answer["card"], Value::Null, "target {target:?}");
            let modal = window.modal(&answer["tab"]);
            assert_eq!(
                modal["place"],
                json!({"card": card, "side": side, "neighbour": !side.is_null()}),
                "target {target:?}"
            );
            assert_eq!(modal["opener"], json!(TAB), "target {target:?}");
            assert_eq!(modal["params"], json!({"url": url}), "target {target:?}");
        } else if side.is_null() {
            assert_eq!(answer["card"], json!(card), "target {target:?}");
        } else {
            // A split place opens in the neighbour toward its side, which a new card made by a split becomes.
            assert!(
                answer["card"].is_string() && answer["card"] != json!(card),
                "target {target:?} answered {answer}"
            );
        }
    }
    for case in cases["addresses"].as_array().expect("addresses") {
        // default: each case names its address.
        let url = case["url"].as_str().unwrap_or_default();
        let answer = window.open_url(from_tab(), url, "");
        if case["accepted"] == true {
            assert!(answer.is_ok(), "address {url:?} answered {answer:?}");
        } else {
            assert_eq!(answer, refused(url), "address {url:?}");
        }
    }
    let lengths = read("text-lengths.json");
    // default: the case names its character.
    let wide = lengths["character"].as_str().unwrap_or_default();
    let limit = lengths["limits"]
        .as_array()
        .expect("limits")
        .iter()
        .find(|limit| limit["name"] == "url.open")
        .expect("the limit url.open");
    // default: the limit names its maximum and its prefix.
    let max = limit["max"].as_u64().unwrap_or_default() as usize;
    let prefix = limit["prefix"].as_str().unwrap_or_default();
    let text_of = |character: &str, count: usize| {
        format!(
            "{prefix}{}",
            character.repeat(count - prefix.chars().count())
        )
    };
    for character in ["a", wide] {
        let longest = text_of(character, max);
        let answer = window.open_url(from_tab(), &longest, "");
        assert!(
            answer.is_ok(),
            "an address of {max} of {character} answered {answer:?}"
        );
        let longer = text_of(character, max + 1);
        assert_eq!(
            window.open_url(from_tab(), &longer, ""),
            refused(&longer),
            "an address of {} of {character}",
            max + 1
        );
    }
}

/// An address opens as a modal whose place is right of the card of its caller and whose opener is the caller, `tab=` names another
/// place, and a modal of an equal address is the same modal.
#[gpui_kit::test]
fn an_address_opens_as_a_modal_whose_place_is_right_of_the_card_of_its_caller(
    app: &mut TestAppContext,
) {
    let mut window = open(app, model(&["browser"]));
    let first = window
        .open_url(from_tab(), "https://sign.test/a", "")
        .expect("the modal");
    assert_eq!(
        first,
        json!({"target": "modal", "plugin": "browser", "card": null, "tab": "dialog/main/browser/@modal-1"})
    );
    assert_eq!(
        window.modals(),
        vec![json!({
            "tab": "dialog/main/browser/@modal-1", "plugin": "browser", "params": {"url": "https://sign.test/a"}, "title": null,
            "place": {"card": "card-2", "side": "right", "neighbour": true}, "opener": TAB, "shown": true,
        })]
    );
    assert_eq!(
        window.open_url(from_tab(), "https://sign.test/a", ""),
        Ok(first)
    );
    let below = window
        .open_url(from_tab(), "https://sign.test/b", "modal,tab=split:bottom")
        .expect("the second modal");
    assert_eq!(
        window.modal(&below["tab"])["place"],
        json!({"card": "card-2", "side": "bottom", "neighbour": true})
    );
    // Core has the focused card and is the opener core.
    let from_core = window
        .open_url(core(), "https://sign.test/c", "")
        .expect("the modal of core");
    let modal = window.modal(&from_core["tab"]);
    assert_eq!(
        (modal["place"]["card"].clone(), modal["opener"].clone()),
        (json!("card-3"), json!("core"))
    );
}

/// The card of the caller is the card of the tab of its surface or of the tab that its tab overlay covers, and the focused card for
/// core and for a surface without a tab, such as a modal; a named card that the layout does not hold is refused.
#[gpui_kit::test]
fn an_address_opens_as_a_tab_in_the_card_of_its_caller_in_a_named_card_or_in_the_neighbour(
    app: &mut TestAppContext,
) {
    let mut window = open(app, model(&["browser"]));
    let tab = window
        .open_url(from_tab(), "https://a.test/tab", "tab")
        .expect("the tab target");
    assert_eq!(
        (
            tab["target"].clone(),
            tab["plugin"].clone(),
            tab["card"].clone()
        ),
        (json!("tab"), json!("browser"), json!("card-2"))
    );
    assert!(
        tab["tab"].as_str().is_some_and(|id| id.starts_with("tab-")),
        "{tab}"
    );
    let first = window
        .open_url(from_tab(), "https://a.test/below-1", "split:bottom")
        .expect("the first split");
    assert!(
        first["card"].is_string() && first["card"] != json!("card-2"),
        "{first}"
    );
    let second = window
        .open_url(from_tab(), "https://a.test/below-2", "split:bottom")
        .expect("the second split");
    assert_eq!(
        second["card"], first["card"],
        "the second split opens in the neighbour"
    );
    assert_ne!(second["tab"], first["tab"]);
    let overlay = json!({"kind": "surface", "surface": format!("overlay/{TAB}/notes-help")});
    assert_eq!(
        window
            .open_url(overlay, "https://a.test/overlay", "tab")
            .map(|answer| answer["card"].clone()),
        Ok(json!("card-2"))
    );
    // An operation gives focus to the card of its result ([layout operations](../../../docs/spec/cli.ko.md)), so the overlay open
    // above left card-2 focused, and the focused card of a caller without a card is card-2 now.
    for caller in [
        core(),
        json!({"kind": "surface", "surface": "dialog/main/browser/@modal-9"}),
    ] {
        assert_eq!(
            window
                .open_url(caller.clone(), "https://a.test/focused", "tab")
                .map(|answer| answer["card"].clone()),
            Ok(json!("card-2")),
            "{caller}"
        );
    }
    let none = window.open_url(from_tab(), "https://a.test/none", "card:card-none");
    assert!(
        none.as_ref()
            .is_err_and(|error| error.contains("card-none")),
        "an unknown card answered {none:?}"
    );
}

/// A caller outside every surface, an address and a target that the rules refuse, a plugin that is not a web plugin of the window, a
/// window without a web plugin, a window with two and no `plugin=`, and a web plugin without the presentation modal are refused, and
/// a refused open opens nothing.
#[gpui_kit::test]
fn core_url_open_refuses_what_it_cannot_open(app: &mut TestAppContext) {
    let mut window = open(app, model(&["browser"]));
    for (caller, url, target, want) in [
        (
            json!({"kind": "outside"}),
            "https://a.test/",
            "",
            "core.url.open opens an address for a surface or for core; the caller is outside every surface",
        ),
        (
            from_tab(),
            "file:///etc/passwd",
            "",
            "file:///etc/passwd is not an http or https address",
        ),
        (
            from_tab(),
            "https://a.test/",
            "window",
            "target window: window is not modal, tab, card:<id> or split:<side>",
        ),
        (
            from_tab(),
            "https://a.test/",
            "modal,plugin=notes",
            "plugin notes is not a web plugin of the window",
        ),
    ] {
        assert_eq!(
            window.open_url(caller, url, target),
            Err(want.to_string()),
            "{url} {target:?}"
        );
    }
    assert_eq!(
        window.modals(),
        Vec::<Value>::new(),
        "a refused open added a modal"
    );
}

#[gpui_kit::test]
fn a_window_without_a_web_plugin_refuses_an_address(app: &mut TestAppContext) {
    let mut window = open(app, model(&[]));
    assert_eq!(
        window.open_url(from_tab(), "https://a.test/", ""),
        Err("the window has no web plugin".to_string())
    );
}

#[gpui_kit::test]
fn a_window_with_two_web_plugins_needs_the_plugin_named(app: &mut TestAppContext) {
    let mut window = open(app, model(&["browser", "plain"]));
    assert_eq!(
        window.open_url(from_tab(), "https://a.test/", ""),
        Err("the window has the web plugins browser, plain; name one with plugin=<id>".to_string())
    );
    assert_eq!(
        window.open_url(from_tab(), "https://a.test/", "modal,plugin=plain"),
        Err("plugin plain does not declare the presentation modal".to_string())
    );
    assert_eq!(
        window
            .open_url(from_tab(), "https://a.test/", "tab,plugin=plain")
            .map(|answer| answer["plugin"].clone()),
        Ok(json!("plain"))
    );
}
