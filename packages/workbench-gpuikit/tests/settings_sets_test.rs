//! The sidebar sets of the settings ([set editor](../../../docs/spec/settings.md#set-editor),
//! [stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)): `core.settings.sets.create`, `update`, `row` and
//! `delete` change the list of the scope that their parameter names and store it through one settings write, `core.settings.set`
//! stores a patch of settings in one write, and the page Sidebar sets shows each set with its usage, its editor and the
//! confirmation of its removal.

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    commands::ModelCommand,
    host_calls::Calls,
    plugin_state::Release,
    registry,
    shell::{Confirm, Model, Project, Shell},
};

/// Host records the settings writes of the window, the arguments of its calls `workspace` of the kind settings.
#[derive(Default)]
struct Host {
    writes: Vec<Value>,
    /// held is the list `held` of the plugin state that the host reports, and logs the arguments of the calls `log`.
    held: Value,
    logs: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// manifest returns the plugin acme with a surface, the sections acme.tree and acme.log, and a settings page whose Search runs the
/// command acme.find.
fn manifest() -> Value {
    let section = |id: &str, name: &str| json!({"id": id, "name": name, "composition": {"kind": "view", "page": "ui/s.html"}, "height": "fill"});
    json!({
        "id": "acme",
        "name": "Acme",
        "mark": "A",
        "icon": "<path d=\"M1 1h14\"/>",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "sections": [section("acme.tree", "Tree"), section("acme.log", "Log")],
        "exposes": {"commands": [{"name": "acme.find", "description": "Finds an entry.",
            "params": {"type": "object", "properties": {"query": {"type": "string"}}}}]},
        "settings": [{"id": "main", "label": "기본", "description": "Acme의 설정.", "sections": [
            {"id": "find", "label": "찾기", "items": [
                {"component": "Search", "command": "acme.find", "placeholder": "항목 찾기"}
            ]}
        ]}]
    })
}

/// model returns the model of a window that loaded acme, whose environment declares the set set-1 on the left side and whose
/// project p has a space whose card a chose the set set-2 on its right side.
fn model() -> Model {
    model_of(manifest())
}

/// model_of returns the model of model for the plugin of manifest.
fn model_of(manifest: Value) -> Model {
    let environment = json!({
        "workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}},
        "sidebars": {
            "sets": [{"id": "set-1", "title": "기본", "sections": ["acme.tree"], "layout": "list"}],
            "links": [{"place": "left", "plugin": null, "set": "set-1"}]
        }
    });
    let mut model = Model::declared("main", &environment, &[manifest]).expect("the model");
    // The window holds the release of each plugin that it loaded, the version that installed.json of the host lists.
    model.releases.insert(
        "acme".into(),
        Release {
            package: "acme".into(),
            version: "1.0.0".into(),
        },
    );
    let state = json!({"root": {"card": "a", "data": {"activeId": "a1",
        "tabs": [{"id": "a1", "plugin": "acme", "title": "a1", "role": null, "origin": {"directory": null}}],
        "sidebars": {"right": {"set": "set-2"}}}}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "프로젝트".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "spaces": [
            {"id": "s1", "title": "SPACE1", "layout": {"state": state, "leader": "a", "lastCard": 1}}
        ]}),
    }];
    model
}

/// store runs command with params on the model as the shell stores it: it applies the change that the command asks for, and returns
/// the id of a created set.
fn store(model: &mut Model, command: &str, params: Value) -> Result<Option<String>, String> {
    let (change, created) = model.sets_change(command, &params)?;
    model.apply_setting(change)?;
    Ok(created)
}

/// sets returns the ids, titles, sections and layouts of the common sets of model.
fn sets(model: &Model) -> Value {
    model.applied("sets").0
}

/// A create takes the first id that no set and no card holds, titled New set with layout list and no sections; an update changes
/// the title or the layout, a row adds a registered section once and removes a row by its index, and each refusal changes nothing.
#[test]
fn the_set_commands_change_the_common_sets() {
    let mut model = model();
    let created = store(&mut model, "core.settings.sets.create", json!({})).expect("the create");
    assert_eq!(
        created.as_deref(),
        Some("set-3"),
        "set-1 is a set and set-2 is chosen by a card"
    );
    assert_eq!(
        sets(&model)[1],
        json!({"id": "set-3", "title": "새 세트", "sections": [], "layout": "list"})
    );
    store(
        &mut model,
        "core.settings.sets.update",
        json!({"id": "set-3", "title": "로그", "layout": "tabs"}),
    )
    .expect("the update");
    store(
        &mut model,
        "core.settings.sets.row",
        json!({"id": "set-3", "action": "add", "section": "acme.log"}),
    )
    .expect("the add");
    store(
        &mut model,
        "core.settings.sets.row",
        json!({"id": "set-3", "action": "add", "section": "acme.tree"}),
    )
    .expect("the second add");
    store(
        &mut model,
        "core.settings.sets.row",
        json!({"id": "set-3", "action": "remove", "index": 0}),
    )
    .expect("the remove");
    assert_eq!(
        sets(&model)[1],
        json!({"id": "set-3", "title": "로그", "sections": ["acme.tree"], "layout": "tabs"})
    );
    let before = sets(&model);
    for (params, error) in [
        (
            json!({"id": "set-3", "action": "add", "section": "acme.tree"}),
            "section acme.tree is already in set set-3",
        ),
        (
            json!({"id": "set-3", "action": "add", "section": "acme.gone"}),
            "unknown section acme.gone",
        ),
        (
            json!({"id": "set-3", "action": "remove", "index": 4}),
            "core.settings.sets.row: set set-3 has no row 4",
        ),
        (
            json!({"id": "set-9", "action": "remove", "index": 0}),
            "core.settings.sets.row: no set set-9",
        ),
    ] {
        assert_eq!(
            store(&mut model, "core.settings.sets.row", params),
            Err(error.to_string())
        );
    }
    assert_eq!(
        store(
            &mut model,
            "core.settings.sets.update",
            json!({"id": "set-3", "title": ""})
        ),
        Err("settings: set set-3 title must be 1 to 40 characters".to_string())
    );
    assert_eq!(sets(&model), before, "a refused change stores nothing");
}

/// A delete removes the set and every link to it in one change, and a set of the project scope is written to the overrides of the
/// shown project.
#[test]
fn a_delete_removes_the_set_and_its_links() {
    let mut model = model();
    let (change, _) = model
        .sets_change("core.settings.sets.delete", &json!({"id": "set-1"}))
        .expect("the delete");
    assert_eq!(change.project, None);
    assert_eq!(
        Value::Object(change.patch.clone()),
        json!({"sets": [], "links": []}),
        "one change writes the sets and the links"
    );
    model.apply_setting(change).expect("the stored delete");
    assert_eq!(sets(&model), json!([]));
    assert_eq!(model.applied("links").0, json!([]));
}

/// core.settings.set writes every key of its patch in one change, checks the sets and the links together after the patch, and
/// refuses an empty patch and an unknown key.
#[test]
fn a_settings_patch_is_one_change() {
    let model = model();
    let change = model
        .set_change(&json!({"patch": {
            "sets": [{"id": "x", "title": "x", "sections": [], "layout": "list"}],
            "links": [{"place": "left", "plugin": null, "set": "x"}]
        }}))
        .expect("a patch of the sets with a link to its new set");
    assert_eq!(change.patch.len(), 2);
    assert_eq!(
        model.set_change(&json!({"patch": {}})).err().as_deref(),
        Some("core.settings.set: the patch names no setting")
    );
    assert_eq!(
        model
            .set_change(&json!({"patch": {"nothing": 1}}))
            .err()
            .as_deref(),
        Some("Unknown setting: nothing")
    );
}

/// The usage line names the side of a link and the cards of a space that chose the set, with the project in the common scope.
#[test]
fn the_usage_names_the_links_and_the_cards() {
    let mut model = model();
    assert_eq!(model.set_users("set-1").as_deref(), Some("왼쪽"));
    assert_eq!(
        model.set_users("set-2").as_deref(),
        Some("프로젝트 · SPACE1 카드 1개")
    );
    store(&mut model, "core.settings.sets.create", json!({})).expect("the create");
    assert_eq!(model.set_users("set-3"), None);
}

/// edit opens the editor of a shown set and null closes it; a confirmation is asked, declined and accepted only for a shown set, and
/// a kind other than set or plugin is refused.
#[test]
fn the_editor_and_the_confirmation_follow_their_commands() {
    let mut model = model();
    model
        .run(ModelCommand::SettingsTabEdit, &json!({"set": "set-1"}))
        .expect("the edit");
    assert_eq!(model.settings.editing.as_deref(), Some("set-1"));
    assert_eq!(
        model
            .run(ModelCommand::SettingsTabEdit, &json!({"set": "set-9"}))
            .err()
            .as_deref(),
        Some("core.settings-tab.edit: no set set-9")
    );
    model
        .run(ModelCommand::SettingsTabEdit, &json!({"set": null}))
        .expect("the close");
    assert_eq!(model.settings.editing, None);
    let confirm = |answer: &str| json!({"kind": "set", "id": "set-1", "answer": answer});
    assert_eq!(
        model.confirm_removal(&confirm("yes")),
        Err("core.settings-tab.confirm: set set-1 has no open confirmation".to_string())
    );
    assert_eq!(model.confirm_removal(&confirm("ask")), Ok(None));
    assert_eq!(
        model.settings.confirm,
        Some(Confirm::Set("set-1".to_string()))
    );
    assert_eq!(model.confirm_removal(&confirm("no")), Ok(None));
    assert_eq!(model.settings.confirm, None);
    assert_eq!(model.confirm_removal(&confirm("ask")), Ok(None));
    assert_eq!(
        model.confirm_removal(&confirm("yes")),
        Ok(Some(Confirm::Set("set-1".to_string())))
    );
    assert_eq!(
        model.confirm_removal(&json!({"kind": "card", "id": "set-1", "answer": "ask"})),
        Err("core.settings-tab.confirm: the kind \"card\" is not set or plugin".to_string())
    );
}

/// open opens a window of 1200 by 1600 that shows model, whose host reports the dark appearance, lists acme as installed, as the
/// model loaded it, and records each settings write.
fn open(
    app: &mut TestAppContext,
    host: Shared,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    open_with(app, host, Map::new())
}

/// open_with opens the window of open with the stored common settings common over the model.
fn open_with(
    app: &mut TestAppContext,
    host: Shared,
    common: Map<String, Value>,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    let mut model = model();
    model.common.extend(common);
    open_model(app, host, model)
}

/// open_model opens the window of open with the model model.
fn open_model(
    app: &mut TestAppContext,
    host: Shared,
    model: Model,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let held = host.lock().expect("the host").held.clone();
    let held = if held.is_null() { json!([]) } else { held };
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| {
        match name {
            "appearance" => return Ok(json!({"mode": "dark"})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => return Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => return Ok(json!([])),
            "pluginsState" => {
                return Ok(
                    json!({"core": "1.0.0", "registry": null, "index": null, "folders": 1, "firstRun": false,
                           "starter": null, "held": held,
                           "installed": {"format": 3, "plugins": {"acme": {"version": "1.0.0", "path": "/plugins/acme/1.0.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}}),
                );
            }
            "sidecarsOutdated" => return Ok(json!([])),
            // A shown plugin page syncs the surfaces of its plugin, as the host answers it.
            "syncSurfaces" => return Ok(json!({"ticket": 1, "placements": []})),
            _ if roles::is_read(name, &argument) => return Ok(roles::status()),
            _ => {}
        }
        if name == "log" {
            host.lock()
                .map_err(|error| error.to_string())?
                .logs
                .push(argument.clone());
        }
        if name == "workspace" && argument["kind"] == "settings" {
            host.lock()
                .map_err(|error| error.to_string())?
                .writes
                .push(argument);
        }
        Ok(Value::Null)
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(1600.)));
    cx.run_until_parked();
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

/// named returns the elements of name in the last frame.
fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// click clicks the element of name at index in the last frame and draws the next frame.
fn click(binder: &Rc<Binder>, cx: &mut VisualTestContext, name: &str, index: usize) {
    let fields = json!({"name": name, "index": index, "action": "click"});
    cx.update(|window, cx| registry::answer(binder, "element.act", &fields, window, cx))
        .unwrap_or_else(|refusal| panic!("{name} {index}: {refusal:?}"));
    redraw(cx);
}

/// perform runs command with params as a press does and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    // A refused command shows as an error toast, so a test does not go on from a refusal it cannot see: the toasts after the command
    // are those before it.
    let read = |cx: &mut VisualTestContext, name: &str| {
        let changed: registry::Changed = Rc::new(|_, _| {});
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": name}), &changed)
            })
        })
        .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
    };
    let before = read(cx, "core.toasts");
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
    redraw(cx);
    let after = read(cx, "core.toasts");
    // The notices hold the text of the refusal that the toast titles.
    if after != before {
        let notices = read(cx, "core.notices");
        panic!("{command} {params} was refused: {after}; the notices are {notices}");
    }
}

/// The page Sidebar sets draws a row for each set; New set stores a new set and opens its editor with the name field, a removal is
/// confirmed under its row, and its yes answer stores the list without the set and the links to it.
#[test]
fn the_sets_page_creates_edits_and_deletes_a_set() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, binder, cx) = open(&mut app, host.clone());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(&shell, cx, "core.settings-tab.nav", json!({"page": "sets"}));
    assert_eq!(named(&binder, "core.settings-tab.set-card").len(), 1);

    click(&binder, cx, "core.settings-tab.create", 0);
    redraw(cx);
    assert_eq!(named(&binder, "core.settings-tab.set-card").len(), 2);
    assert_eq!(
        named(&binder, "core.settings-tab.set-title").len(),
        1,
        "the created set opens its editor"
    );
    let writes = host.lock().expect("the host").writes.clone();
    assert_eq!(
        writes,
        [json!({"kind": "settings", "patch": {"sets": [
            {"id": "set-1", "title": "기본", "sections": ["acme.tree"], "layout": "list"},
            {"id": "set-3", "title": "새 세트", "sections": [], "layout": "list"}
        ]}})]
    );

    click(&binder, cx, "core.settings-tab.delete", 0);
    assert_eq!(named(&binder, "core.settings-tab.confirm-yes").len(), 1);
    click(&binder, cx, "core.settings-tab.confirm-yes", 0);
    redraw(cx);
    assert_eq!(named(&binder, "core.settings-tab.set-card").len(), 1);
    let writes = host.lock().expect("the host").writes.clone();
    assert_eq!(
        writes.last(),
        Some(&json!({"kind": "settings", "patch": {
            "sets": [{"id": "set-3", "title": "새 세트", "sections": [], "layout": "list"}],
            "links": []
        }}))
    );
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert!(failures.is_empty(), "{failures:?}");
}

/// `core.settings.link` stores the link of a place and a plugin to a set of its scope in place of the one that stands, and `off`
/// removes it; a set that the scope does not hold, a place that no link has, a plugin on a general side or none on another place and
/// `inherit` are refused with the texts of the page and change nothing
/// ([sidebar choices](../../../docs/spec/settings.md#sidebar-choices)).
#[test]
fn core_settings_link_stores_a_link_or_removes_it_with_off() {
    let mut model = model();
    let link = |model: &Model, params: Value| model.link_change(&params);
    let change = link(
        &model,
        json!({"place": "window-right", "plugin": "acme", "set": "set-1", "scope": "common"}),
    )
    .expect("the plugin link");
    model.apply_setting(change).expect("the stored link");
    assert_eq!(
        model.applied("links").0,
        json!([
            {"place": "left", "plugin": null, "set": "set-1"},
            {"place": "window-right", "plugin": "acme", "set": "set-1"},
        ])
    );
    let change = link(
        &model,
        json!({"place": "left", "plugin": null, "set": "off"}),
    )
    .expect("the removal");
    model.apply_setting(change).expect("the stored removal");
    assert_eq!(
        model.applied("links").0,
        json!([{"place": "window-right", "plugin": "acme", "set": "set-1"}])
    );
    for (params, error) in [
        (
            json!({"place": "left", "plugin": null, "set": "set-9"}),
            "unknown set set-9",
        ),
        (
            json!({"place": "rail", "plugin": null, "set": "off"}),
            "unknown place rail",
        ),
        (
            json!({"place": "left", "plugin": "acme", "set": "set-1"}),
            "invalid plugin for left",
        ),
        (
            json!({"place": "card-left", "plugin": null, "set": "set-1"}),
            "invalid plugin for card-left",
        ),
        (
            json!({"place": "card-left", "plugin": "acme", "set": "inherit"}),
            "card-left has no inherit choice",
        ),
    ] {
        assert_eq!(
            link(&model, params.clone()).map(|change| change.patch),
            Err(error.to_string()),
            "{params}"
        );
    }
}

/// role returns the elements of name with the role role in the last frame.
fn role(binder: &Binder, name: &str, role: &str) -> Vec<Element> {
    named(binder, name)
        .into_iter()
        .filter(|element| element.role == Some(role))
        .collect()
}

/// choose chooses value in the select of name at index in the last frame and draws the next frame.
fn choose(binder: &Rc<Binder>, cx: &mut VisualTestContext, name: &str, index: usize, value: &str) {
    let fields = json!({"name": name, "index": index, "action": "input", "value": value});
    cx.update(|window, cx| registry::answer(binder, "element.act", &fields, window, cx))
        .unwrap_or_else(|refusal| panic!("{name} {index}: {refusal:?}"));
    redraw(cx);
}

/// last_write returns the last settings write of host.
fn last_write(host: &Shared) -> Option<Value> {
    host.lock().expect("the host").writes.last().cloned()
}

/// The group Sidebar of the workspace page draws its Order as the side list: one row core.settings-tab.side-row for each side in the
/// stored order, each with the set select core.settings-tab.link of its place, disabled while the switch of the side is off, the
/// switch of the side and the buttons ↑ and ↓. A choice of the select runs `core.settings.link` and a move writes the whole new order
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
#[test]
fn the_workspace_sidebar_order_draws_each_side_with_its_set_select() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, binder, cx) = open(&mut app, host.clone());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "workspace"}),
    );
    assert_eq!(role(&binder, "core.settings-tab.side-row", "listitem").len(), 4);
    assert_eq!(role(&binder, "core.settings-tab.side", "switch").len(), 4);
    let links = role(&binder, "core.settings-tab.link", "combobox");
    assert_eq!(links.len(), 4, "one set select for each side");
    assert_eq!(
        links[0].facts.text.as_deref(),
        Some("기본"),
        "left links set-1"
    );
    assert_eq!(links[1].facts.text.as_deref(), Some("사용 안 함"));
    assert_eq!(links[0].facts.disabled, Some(false));
    assert_eq!(
        links[2].facts.disabled,
        Some(true),
        "the select of top, which is off, is disabled"
    );
    assert_eq!(named(&binder, "core.settings-tab.order").len(), 8);

    choose(&binder, cx, "core.settings-tab.link", 1, "set-1");
    assert_eq!(
        last_write(&host),
        Some(json!({"kind": "settings", "patch": {"links": [
            {"place": "left", "plugin": null, "set": "set-1"},
            {"place": "right", "plugin": null, "set": "set-1"}
        ]}}))
    );
    click(&binder, cx, "core.settings-tab.order", 1);
    assert_eq!(
        last_write(&host),
        Some(
            json!({"kind": "settings", "patch": {"sidebarOrder": ["right", "left", "top", "bottom"]}})
        ),
        "↓ of the first row moves left under right"
    );
}

/// The page of a plugin with a surface draws the groups Window sidebars and Card sidebar, each a side list of four rows without
/// switches whose set select links the place `window-<side>` or `card-<side>` of the plugin, and whose moves write
/// `<plugin>.win.order` or `<plugin>.card.order` ([plugin page](../../../docs/spec/settings.md#plugin-page)).
#[test]
fn a_plugin_page_draws_its_window_and_card_orders_with_their_set_selects() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, binder, cx) = open(&mut app, host.clone());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "acme"}),
    );
    assert_eq!(role(&binder, "core.settings-tab.side-row", "listitem").len(), 8);
    assert!(
        role(&binder, "core.settings-tab.side", "switch").is_empty(),
        "a plugin list has no switches"
    );
    let links = role(&binder, "core.settings-tab.link", "combobox");
    assert_eq!(links.len(), 8);
    assert!(
        links.iter().all(|link| link.facts.disabled == Some(false)),
        "a plugin select has no switch that disables it"
    );

    choose(&binder, cx, "core.settings-tab.link", 4, "set-1");
    assert_eq!(
        last_write(&host),
        Some(json!({"kind": "settings", "patch": {"links": [
            {"place": "left", "plugin": null, "set": "set-1"},
            {"place": "card-left", "plugin": "acme", "set": "set-1"}
        ]}}))
    );
    click(&binder, cx, "core.settings-tab.order", 3);
    assert_eq!(
        last_write(&host),
        Some(
            json!({"kind": "settings", "patch": {"acme.win.order": ["left", "top", "right", "bottom"]}})
        ),
        "↓ of the second row of the window list moves right under top"
    );
}

/// The page of a plugin that declares sections draws the group Sections with one read-only chip per section in declaration order,
/// each the element `core.settings-tab.value-chip` with its section name ([plugin page](../../../docs/spec/settings.md#plugin-page)).
#[test]
fn a_plugin_page_draws_the_sections_of_its_plugin_as_chips() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app, Shared::default());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "acme"}),
    );
    let changed: registry::Changed = Rc::new(|_, _| {});
    let tab = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status(
                    "status.get",
                    &json!({"name": "core.settings-tab"}),
                    &changed,
                )
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.settings-tab: {refusal:?}"));
    assert_eq!(
        (&tab["page"], &tab["plugin"]),
        (&json!("plugin"), &json!("acme")),
        "the tab shows {tab}"
    );
    let chips: Vec<String> = named(&binder, "core.settings-tab.value-chip")
        .into_iter()
        .map(|chip| chip.facts.text.unwrap_or_default())
        .collect();
    let drawn: Vec<String> = binder
        .tree()
        .into_iter()
        .map(|element| element.name.to_string())
        .collect();
    assert_eq!(chips, ["Tree", "Log"], "the frame drew {drawn:?}");
}

/// A search that matches the sidebar order shows its Order card as one row of the result: the side list of the four sides, each with
/// its set select ([search](../../../docs/spec/settings.md#search)).
#[test]
fn a_search_result_draws_the_sidebar_order_card() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app, Shared::default());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.find",
        json!({"query": "사이드바 순서"}),
    );
    assert_eq!(role(&binder, "core.settings-tab.side-row", "listitem").len(), 4);
    assert_eq!(role(&binder, "core.settings-tab.link", "combobox").len(), 4);
}

/// The Search of a plugin page is drawn as the text field `core.settings-tab.item-search`
/// ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn a_plugin_page_draws_its_search_as_the_item_search() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app, Shared::default());
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "acme"}),
    );
    let searches = named(&binder, "core.settings-tab.item-search");
    assert_eq!(searches.len(), 1, "the page draws one item search");
    assert_eq!(
        searches[0].role,
        Some("textbox"),
        "the item search is a text field"
    );
}

/// recorded returns how often the log of host holds the record `workbench.record.error` of the text text.
fn recorded(host: &Shared, text: &str) -> usize {
    host.lock()
        .expect("the host")
        .logs
        .iter()
        .flat_map(|log| {
            log["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|event| {
            event["event"] == "workbench.record.error" && event["fields"]["text"] == text
        })
        .count()
}

/// draws runs a few frames, so the errors that a frame queued reach the log.
fn draws(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        redraw(cx);
    }
}

/// A held operation of an action that this build does not know, as the host may report, draws its row without the held action and
/// records its error once. This proves the fallback of 25.78, which was Green before this test.
#[test]
fn a_held_action_that_is_not_known_draws_no_held_row_and_records_once() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").held =
        json!([{"plugin": "acme", "action": "rebuild", "sidecars": []}]);
    let (shell, binder, cx) = open(&mut app, host.clone());
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "installed"}),
    );
    draws(cx);
    assert_eq!(
        recorded(&host, "plugin acme holds an unknown action rebuild"),
        1
    );
    let texts: Vec<String> = binder
        .tree()
        .into_iter()
        .filter_map(|element| element.facts.text)
        .collect();
    assert!(
        !texts.iter().any(|text| text.contains("끝내고")),
        "no held action is drawn: {texts:?}"
    );
}

/// A stored mode that is no text draws the theme swatches in the dark scheme and records its error once.
#[test]
fn a_stored_mode_that_is_no_text_draws_the_swatches_dark_and_records_once() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let common = Map::from_iter([("mode".to_string(), json!(5))]);
    let (shell, binder, cx) = open_with(&mut app, host.clone(), common);
    perform(&shell, cx, "core.settings-tab.nav", json!({"page": "look"}));
    draws(cx);
    assert_eq!(recorded(&host, "the shown setting mode is no text"), 1);
    assert!(
        !named(&binder, "core.settings-tab.theme").is_empty(),
        "the swatches are drawn"
    );
}

/// A stored gap and size outside their ranges draw the Slider and the Stepper clamped into the range, each recording its error once.
#[test]
fn a_stored_value_outside_its_range_draws_clamped_and_records_once() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let common = Map::from_iter([
        ("gap".to_string(), json!(99)),
        ("size".to_string(), json!(99)),
    ]);
    let (shell, _, cx) = open_with(&mut app, host.clone(), common);
    perform(&shell, cx, "core.settings-tab.nav", json!({"page": "look"}));
    draws(cx);
    let logs = host.lock().expect("the host").logs.clone();
    let errors: Vec<String> = logs
        .iter()
        .flat_map(|log| {
            log["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|event| event["event"] == "workbench.record.error")
        .filter_map(|event| event["fields"]["text"].as_str().map(str::to_string))
        .collect();
    let slider = errors
        .iter()
        .filter(|text| text.starts_with("the slider") && text.contains("value 99"))
        .count();
    let stepper = errors
        .iter()
        .filter(|text| text.starts_with("the stepper") && text.contains("value 99"))
        .count();
    assert_eq!((slider, stepper), (1, 1), "the records {errors:?}");
    // Each box shows the value clamped into the range of its item: the gap 0 to 32 and the text size 10 to 20.
    let shown = |key: &str, cx: &mut VisualTestContext| {
        let field = cx.update(|_, cx| {
            shell
                .read(cx)
                .fields()
                .settings_numbers
                .get(key)
                .expect("the value field")
                .state()
                .clone()
        });
        cx.update(|_, cx| field.read(cx).value().to_string())
    };
    assert_eq!(
        (shown("gap", cx), shown("size", cx)),
        ("32".to_string(), "20".to_string())
    );
}

/// An AccountList item of a plugin page with four commands, which the reader of the window does not refuse, draws its rows without
/// the fifth command and records its error once. This proves the fallback of declared_command.
#[test]
fn an_account_list_with_four_commands_records_its_missing_command_once() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let command = |name: &str| {
        json!({"name": name, "description": "Runs the account step.",
               "params": {"type": "object"}})
    };
    let mut manifest = manifest();
    manifest["exposes"]["commands"] = json!([
        command("acme.add"), command("acme.remove"), command("acme.login"), command("acme.cancel")
    ]);
    manifest["settings"][0]["sections"][0]["items"] = json!([{
        "component": "AccountList", "source": "acme.accounts",
        "commands": ["acme.add", "acme.remove", "acme.login", "acme.cancel"]
    }]);
    let (shell, _, cx) = open_model(&mut app, host.clone(), model_of(manifest));
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "acme"}),
    );
    draws(cx);
    assert_eq!(
        recorded(&host, "the AccountList item has no command 5"),
        1
    );
}
