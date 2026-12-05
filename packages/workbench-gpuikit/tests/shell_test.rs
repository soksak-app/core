//! The shell is the root view of a window of the workbench: it composes the screens of the window from the components of the
//! component set, and its elements run the declared commands on the model of the window
//! ([gpuikit workbench](../../../docs/spec/hosts.md#gpuikit-workbench)).

use std::rc::Rc;

use gpui_kit::{Entity, Role, TestAppContext, VisualTestContext, base::test_support, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    declarations::declarations,
    registry::answer,
    shell::{Model, Project, Screen, Shell},
};

/// project returns a project of two spaces whose first space holds the cards a, with the tabs a1 and a2, and b beside it.
fn project(id: &str, pinned: bool) -> Project {
    let card = |card: &str, tabs: &[&str]| {
        json!({
            "card": card,
            "data": {
                "activeId": tabs[0],
                "tabs": tabs
                    .iter()
                    .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}")}))
                    .collect::<Vec<Value>>(),
            },
        })
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", &["a1", "a2"])},
        {"share": 0.5, "node": card("b", &["b1"])},
    ]}});
    Project {
        id: id.to_string(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": state}},
                {"id": "s2", "title": "space 2", "layout": {"state": {"root": card("c", &["c1"])}}},
            ],
        }),
    }
}

/// open opens a window of 1200 by 800 whose shell shows model, draws a frame and returns the binder, the shell and the window.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    (binder, shell, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// count returns the number of the elements of name in the last frame.
fn count(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name)
        .count()
}

/// press clicks the element of name at index in the last frame through the binder and draws the next frame.
fn press(binder: &Binder, cx: &mut VisualTestContext, name: &str, index: usize) {
    let pressed = cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "index": index, "action": "click"}),
            window,
            cx,
        )
    });
    assert!(pressed.is_ok(), "{name} {index}: {pressed:?}");
    redraw(cx);
}

/// workspace returns the declared model with the projects p and q, p pinned, and p shown.
fn workspace() -> Model {
    let mut model = Model::declared().expect("the declared model");
    model.projects = vec![project("p", true), project("q", false)];
    model
}

#[test]
fn a_frame_of_the_shell_commits_the_tree_of_that_frame() {
    let mut app = TestAppContext::single();
    let (binder, _, cx) = open(&mut app, Model::declared().expect("the declared model"));
    binder.begin();
    binder.record("core.card.tab".into(), None, None, None, None, None);
    binder.commit();
    redraw(cx);
    assert_eq!(
        count(&binder, "core.tab"),
        0,
        "the shell kept the tree of an earlier frame"
    );
}

#[test]
fn a_window_without_a_shown_project_shows_the_project_home_with_its_projects() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Home
    );
    for name in [
        "core.chrome.bar",
        "core.chrome.projects",
        "core.chrome.settings",
        "core.chrome.notices",
        "core.home.search",
        "core.home.add",
        "core.home.status.projects",
    ] {
        assert_eq!(count(&binder, name), 1, "{name}");
    }
    assert_eq!(
        count(&binder, "core.home.open"),
        2,
        "a row for each project"
    );
    assert_eq!(
        count(&binder, "core.card"),
        0,
        "the project home shows no card"
    );
}

#[test]
fn opening_a_project_shows_its_tab_its_spaces_and_the_cards_of_its_active_space() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Work
    );
    assert_eq!(
        count(&binder, "core.project-tab"),
        1,
        "the tab of the opened project"
    );
    assert_eq!(count(&binder, "core.space-tab"), 2, "a tab for each space");
    assert_eq!(
        count(&binder, "core.space-tab.close"),
        2,
        "two spaces can close"
    );
    assert_eq!(count(&binder, "core.card"), 2, "the cards a and b");
    assert_eq!(count(&binder, "core.card.tab"), 3, "the tabs a1, a2 and b1");
    assert_eq!(
        count(&binder, "core.chrome.left"),
        1,
        "the switches of the window sidebars"
    );
    assert_eq!(count(&binder, "core.statusbar.cards"), 1);
}

#[test]
fn pressing_a_space_tab_and_a_card_tab_changes_the_shown_space_and_the_active_tab() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    press(&binder, cx, "core.card.tab", 1);
    let active = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]
            ["node"]["data"]["activeId"]
            .clone()
    });
    assert_eq!(active, json!("a2"));
    press(&binder, cx, "core.space-tab", 1);
    assert_eq!(count(&binder, "core.card"), 1, "the card c of the space s2");
}

#[test]
fn the_settings_tab_shows_its_menu_and_the_page_that_its_menu_chooses() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.chrome.settings", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Settings
    );
    for name in [
        "core.settings-tab.pane",
        "core.settings-tab.find",
        "core.settings-tab.chip",
    ] {
        assert_eq!(count(&binder, name), 1, "{name}");
    }
    assert_eq!(
        count(&binder, "core.chrome.settings"),
        0,
        "the tab shows no settings button"
    );
    let pages = declarations().settings_pages().len();
    assert_eq!(
        count(&binder, "core.settings-tab.nav"),
        pages,
        "an item for each page"
    );
    let last = declarations()
        .settings_menu()
        .last()
        .and_then(|group| group["pages"].as_array())
        .and_then(|pages| pages.last())
        .and_then(Value::as_str)
        .expect("the last page of the menu")
        .to_string();
    press(&binder, cx, "core.settings-tab.nav", pages - 1);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().settings.page.clone()),
        last
    );
}

#[test]
fn a_command_without_a_handler_shows_its_error_as_a_toast_that_closes() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(
        count(&binder, "core.notices.close"),
        0,
        "no toast without an error"
    );
    press(&binder, cx, "core.home.add", 0);
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].place, "core.home.add");
    assert_eq!(
        count(&binder, "core.notices.close"),
        1,
        "the toast of the error"
    );
    press(&binder, cx, "core.notices.close", 0);
    assert_eq!(count(&binder, "core.notices.close"), 0, "the closed toast");
}

#[test]
fn the_bell_opens_the_notice_center_and_the_debug_view_opens_over_the_window() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.chrome.notices", 0);
    assert_eq!(count(&binder, "core.notices.panel"), 1);
    press(&binder, cx, "core.notices.toggle", 0);
    assert_eq!(count(&binder, "core.notices.panel"), 0);
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.debug.open", &json!({}));
            cx.notify();
        })
    });
    redraw(cx);
    assert_eq!(count(&binder, "core.debug.card"), 1);
    press(&binder, cx, "core.debug.close", 0);
    assert_eq!(count(&binder, "core.debug.card"), 0);
}

/// type_into enters text into the element name, as typing the text does, and draws the next frame.
fn type_into(binder: &Binder, cx: &mut VisualTestContext, name: &str, text: &str) {
    let typed = cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "action": "input", "value": text}),
            window,
            cx,
        )
    });
    assert!(typed.is_ok(), "{name} {text}: {typed:?}");
    redraw(cx);
}

/// The home search runs `core.home.search {query}` with the typed text, and the list keeps each project whose name or path holds
/// the query without its surrounding spaces, in any letter case; a query that matches no project shows the line of its form
/// ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn typing_in_the_home_search_filters_the_home_by_name_and_path() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    type_into(&binder, cx, "core.home.search", " Project Q ");
    assert_eq!(count(&binder, "core.home.open"), 1, "the row of q");
    type_into(&binder, cx, "core.home.search", "/PROJECTS/P");
    assert_eq!(count(&binder, "core.home.open"), 1, "the row of p");
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().shown.clone()),
        Some("p".to_string()),
        "the path matched the row of p"
    );
    press(&binder, cx, "core.statusbar.home", 0);
    for (query, line) in [
        ("zeta", "core.home.no-results"),
        ("~/elsewhere", "core.home.path"),
        ("git@host:repo.git", "core.home.clone"),
    ] {
        type_into(&binder, cx, "core.home.search", query);
        assert_eq!(count(&binder, "core.home.open"), 0, "{query}: no row");
        assert_eq!(count(&binder, line), 1, "{query}: the line {line}");
    }
    type_into(&binder, cx, "core.home.search", "");
    assert_eq!(
        count(&binder, "core.home.open"),
        2,
        "an empty query keeps every row"
    );
    assert_eq!(count(&binder, "core.home.no-results"), 0);
}

/// switches returns the on state of each window sidebar switch of the last frame from the accessibility tree, in the order of the
/// sides.
fn switches(cx: &mut VisualTestContext) -> Vec<Option<bool>> {
    let buttons = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .map(|snapshot| (snapshot.label().map(str::to_string), snapshot.checked()))
            .collect::<Vec<_>>()
    });
    ["왼쪽", "오른쪽", "위", "아래"]
        .iter()
        .map(|side| {
            let label = format!("{side} 사이드바 보이기");
            let found = buttons
                .iter()
                .find(|(text, _)| text.as_deref() == Some(label.as_str()))
                .unwrap_or_else(|| panic!("no switch {label} in {buttons:?}"));
            found.1
        })
        .collect()
}

/// A window sidebar switch shows the applied value of its side: the project value while the shown project overrides the side, else
/// the stored common value, else the declared default; so each switch is on exactly when its sidebar shows
/// ([window tools](../../../docs/spec/external-sidebars.md#window-tools)).
#[test]
fn each_sidebar_switch_is_on_exactly_when_its_applied_setting_shows_the_sidebar() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.common.insert("left".into(), json!(false));
    model.common.insert("top".into(), json!(true));
    model.projects[0]
        .settings
        .insert("right".into(), json!(false));
    model.projects[0]
        .settings
        .insert("bottom".into(), json!(true));
    let (binder, _, cx) = open(&mut app, model);
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        switches(cx),
        [Some(false), Some(false), Some(true), Some(true)],
        "the switches of p, which overrides right and bottom"
    );
    press(&binder, cx, "core.statusbar.home", 0);
    press(&binder, cx, "core.home.open", 1);
    assert_eq!(
        switches(cx),
        [Some(false), Some(true), Some(true), Some(false)],
        "the switches of q, which overrides no side"
    );
}
