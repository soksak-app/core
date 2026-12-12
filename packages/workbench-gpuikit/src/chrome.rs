//! The chrome bar and the status bar of a window ([window tools](../../../docs/spec/external-sidebars.md#window-tools),
//! [status bar](../../../docs/spec/external-sidebars.md#status-bar)): the page composes them from the title bar and bar components.

use gpui_kit::{IntoElement, Pixels, SharedString, Window, px};
use serde_json::json;

use crate::{
    components::project_tint,
    components_bars::{
        HomeStatusBarValues, WorkStatusBarLayersItem, WorkStatusBarRoomsItem, WorkStatusBarValues,
        home_status_bar, work_status_bar,
    },
    components_cards::TabRenameField,
    components_chrome::{
        ChromeAct, ChromeBar, ChromeBarAdd, ChromeBell, ChromeBellCount, ChromeBrand, ChromeSwitch,
        ChromeToolSeparator, ChromeTools, ProjectTabs, SettingsChip, chrome_height,
    },
    components_home::{ProjectTab, ProjectTabClose},
    declarations::declarations,
    settings_controls::Command,
    shell::{Draw, Screen},
    shortcuts::shortcut_hint,
};

/// The window sidebars in the order of their switches, with the element names of the switches and the names that their labels give
/// the sidebars.
const SIDES: [(&str, &str, &str); 4] = [
    ("left", "core.chrome.left", "왼쪽"),
    ("right", "core.chrome.right", "오른쪽"),
    ("top", "core.chrome.top", "위"),
    ("bottom", "core.chrome.bottom", "아래"),
];

/// chrome_bar draws the bar of the window, ChromeBar of docs/spec/components/menu.json: the brand, the tabs of the projects of the window with the button that adds
/// one while the work is in front, the chip of the open settings tab, and the tools of the screen in front with the bell last. Each
/// window sidebar switch shows the applied value of its side and writes its negation to the scope that the value comes from.
pub fn chrome_bar(draw: &Draw) -> impl IntoElement {
    let model = draw.model;
    let look = draw.frame;
    let screen = model.screen();
    // The project tabs are the row ProjectTabs of docs/spec/components/menu.json, which takes the room of the bar that is left and
    // stands its tabs and the add button tabs-gap apart, as the page fills its .tabs row; the project home hides it.
    let mut tabs = ProjectTabs::new(screen == Screen::Home, look);
    // The tools take the push of the project home, the screen of body[data-screen=home] of the page.
    let mut tools = ChromeTools::new(screen == Screen::Home, look);
    let mut bar = ChromeBar::new(
        draw.binder,
        "core.chrome.bar",
        chrome_height(&look),
        px(model.controls_width),
        look,
    )
    .brand(
        ChromeBrand::new(
            draw.binder,
            "core.chrome.projects",
            "soksak",
            "brand-logo",
            look,
        )
        .on_press(draw.press("core.projects.browse", json!({}))),
    );
    if screen != Screen::Home && project_tabs_place(draw) == "top" {
        tabs = tabs.children(bar_tabs(draw)).part(
            ChromeBarAdd::new(draw.binder, "core.project-tab.add", "+", "project", look)
                .on_press(draw.press("core.projects.browse", json!({}))),
        );
    }
    let mut bar = bar.part(tabs);
    if model.settings.open {
        bar = bar.part(
            SettingsChip::new(
                draw.binder,
                (
                    "core.settings-tab.chip".into(),
                    "core.settings-tab.close".into(),
                ),
                ("설정".into(), "설정 탭 닫기".into()),
                model.settings.front,
                look,
            )
            .on_open(draw.press("core.settings.open", json!({})))
            .on_close(draw.press("core.settings.close", json!({}))),
        );
    }
    if screen == Screen::Work {
        for (side, name, title) in SIDES {
            let (value, scope) = model.applied(side);
            let Some(on) = value.as_bool() else {
                panic!("the applied setting {side} of the {scope} scope is no boolean: {value}")
            };
            tools = tools.part(
                ChromeSwitch::new(
                    draw.binder,
                    name,
                    format!("{title} 사이드바 보이기"),
                    format!("panel-{side}"),
                    on,
                    look,
                )
                .on_press(draw.press(
                    "core.settings.change",
                    json!({"key": side, "value": !on, "scope": scope}),
                )),
            );
        }
        tools = tools.part(ChromeToolSeparator::new(look));
    }
    if screen != Screen::Settings {
        tools = tools.part(
            ChromeAct::new(
                draw.binder,
                "core.chrome.settings",
                "설정",
                "settings",
                look,
            )
            .on_press(draw.press("core.settings.open", json!({}))),
        );
    }
    // The bell is the last element of the title bar, ChromeBell of docs/spec/components/menu.json, pressed while the notice center is
    // open; its badge is the count ChromeBellCount of the unread notices, in the tone problem while one is a warning or an error, and
    // none while every notice is read (docs/spec/notifications.md#bell).
    let unread = model.notices.unread();
    let bell = ChromeBell::new(
        draw.binder,
        "core.chrome.notices",
        bell_title(unread),
        "bell",
        model.notices.open,
        look,
    )
    .on_press(draw.press("core.notices.toggle", json!({})));
    let tone = if model.notices.problems() {
        "problem"
    } else {
        ""
    };
    let bell = match unread {
        0 => bell,
        unread => bell.count(ChromeBellCount::new(tone, unread.to_string(), look)),
    };
    bar.part(tools.part(bell))
}

/// bell_title is the name and the tooltip of the bell: the notice center, with the number of the unread notices while there are some.
pub fn bell_title(unread: usize) -> String {
    match unread {
        0 => "알림 센터".to_string(),
        unread => format!("알림 센터, 읽지 않음 {unread}개"),
    }
}

/// project_tabs_place is the applied setting projectTabs, the place of the project tabs: `top`, `bottom`, `left` or `right`
/// ([values](../../../docs/spec/settings.md#values)).
pub fn project_tabs_place(draw: &Draw) -> String {
    let (value, scope) = draw.model.applied("projectTabs");
    let Some(place) = value.as_str() else {
        panic!("the applied setting projectTabs of the {scope} scope is no text: {value}")
    };
    place.to_string()
}

/// bar_tabs draws the tabs of the projects of the window as chips of a bar, the title bar or the row under the work area: each the
/// bar tab of its project, or the rename field while it is renamed.
pub fn bar_tabs(draw: &Draw) -> impl IntoIterator<Item = impl IntoElement> {
    let model = draw.model;
    let mut tabs = Vec::new();
    for id in &model.open {
        let Some(project) = model.project(id) else {
            continue;
        };
        if renamed(draw, "project", &project.id) {
            tabs.push(rename_field(draw, false).into_any_element());
            continue;
        }
        tabs.push(
            ProjectTab::new(
                draw.binder,
                "core.project-tab",
                project.id.clone(),
                project.title.clone(),
                draw.frame,
            )
            .on(model.shown.as_deref() == Some(project.id.as_str()))
            .tint(project_tint(&project.record))
            .activity(
                "core.activity.project",
                model.project_activity(&project.id).map(str::to_string),
            )
            .command(Command::new(
                "core.project.activate",
                json!({"id": project.id}),
            ))
            .on_rename(draw.press(
                "core.rename.begin",
                json!({"kind": "project", "id": project.id}),
            ))
            .close(ProjectTabClose::new(
                draw.binder,
                "core.project-tab.close",
                draw.press("core.project.close", json!({"id": project.id})),
                draw.frame,
            ))
            .into_any_element(),
        );
    }
    tabs
}

/// renamed returns whether the rename in progress renames the target kind id.
pub fn renamed(draw: &Draw, kind: &str, id: &str) -> bool {
    draw.model
        .renaming
        .as_ref()
        .is_some_and(|renaming| renaming.kind == kind && renaming.id == id)
}

/// rename_field draws the rename field in the place of a project or a space tab, `bar-tab-root-w` wide with the text of a tab name,
/// whose typed text runs `core.rename.set`, Enter and the loss of the focus `core.rename.commit` and Escape `core.rename.cancel`.
pub fn rename_field(draw: &Draw, grow: bool) -> TabRenameField {
    let look = draw.frame;
    // The field of a group name has the text size of the name and grows into its room; the field of a tab has its width.
    let text = match grow {
        true => draw.look.text("text-small-at-base"),
        false => look.text("text-control-at-base"),
    };
    TabRenameField::new(
        draw.binder,
        "core.rename.input",
        draw.fields.rename.state(),
        (look.length("bar-tab-root-w"), text),
        grow,
        look,
    )
    .on_change(draw.input("core.rename.set", "value"))
    .on_commit(draw.rename_commit())
    .on_cancel(draw.press("core.rename.cancel", json!({})))
}

/// status_bar_height returns the height of the status bar, the chrome token `statusbar-h`.
pub fn status_bar_height(_: &Draw) -> Pixels {
    declarations().length("statusbar-h")
}

/// status_layers returns the layer buttons of the status bar, one of each layer of the shown space that keeps a button of its own in
/// status order, with the declared icon of its plugin, which is empty for a plugin that declares none or is not loaded, and an empty
/// title and activity while the layer has none, and the waiting button of each room of the idle layers
/// ([layers](../../../docs/spec/plugins.md#layers), Status bar).
fn status_layers(
    model: &crate::shell::Model,
) -> (Vec<WorkStatusBarLayersItem>, Vec<WorkStatusBarRoomsItem>) {
    let folded = model.folded_layers();
    let shown = model.shown_layers();
    let layers = folded
        .layers
        .iter()
        .filter_map(|kept| shown.iter().find(|layer| layer.id() == kept.tab))
        .map(|layer| {
            // default: a tab without a text plugin names no plugin, so it finds no icon and draws its empty title.
            let plugin = layer.tab["plugin"].as_str().unwrap_or_default();
            let icon = model
                .plugins
                .iter()
                .find(|each| each.id == plugin)
                .and_then(|each| each.icon.as_deref())
                .map(crate::components::plugin_icon)
                // default: a plugin that declares no icon, or is not loaded, draws the empty icon, as its tab does.
                .unwrap_or_default();
            WorkStatusBarLayersItem {
                tab: layer.id().to_string().into(),
                plugin: plugin.to_string().into(),
                title: model
                    .labels
                    .get(layer.id())
                    .cloned()
                    // default: a layer whose view reported no title draws the empty title, which the bar replaces with its plugin.
                    .unwrap_or_default()
                    .into(),
                icon: icon.into(),
                // default: a layer whose tab reports no activity draws the empty activity, which the bar draws as idle.
                activity: model.tab_activity_of(layer.id()).unwrap_or("").into(),
                shown: layer.shown,
                form: SharedString::default(),
            }
        })
        .collect();
    let rooms = folded
        .rooms
        .iter()
        .map(|room| WorkStatusBarRoomsItem {
            // default: the room None of the layers without a home has the empty key, which keys its waiting button with no item.
            room: room.room.clone().unwrap_or_default().into(),
            count: room.layers.len(),
        })
        .collect();
    (layers, rooms)
}

/// status_bar draws the status bar of the window, width by height, from the bars of statusBar in `docs/spec/components/status.json`
/// ([status bar](../../../docs/spec/external-sidebars.md#status-bar)): on the project home the status line homeStatusBar with the counts
/// of the projects and the plugins, the plugins once the window has read them; on the work screen the bar workStatusBar with the entry
/// back to the project home, the project, the count of its cards, the theme and at the end the key hint of the settings, the key of
/// `core.settings.open` in the key text of the platform, which is left out while that key is empty.
pub fn status_bar(draw: &Draw, width: Pixels, height: Pixels, window: &Window) -> impl IntoElement {
    let model = draw.model;
    let look = draw.frame;
    let line = look.palette.bw;
    let press = |command: &str| draw.press(command, json!({}));
    let size = (
        crate::components_spec::SpecLength::Px(f32::from(width)),
        crate::components_spec::SpecLength::Px(f32::from(height)),
    );
    match model.opened().filter(|_| model.screen() != Screen::Home) {
        None => {
            let counts = model.plugin_counts().and_then(Result::ok);
            let values = HomeStatusBarValues {
                projects: model.projects.len(),
                open: model.open.len(),
                enabled: counts.as_ref().map_or(0, |counts| counts.enabled),
                installed: counts.as_ref().map_or(0, |counts| counts.installed),
                plugins_read: counts.is_some(),
                can_return: model.opened().is_some(),
            };
            home_status_bar(draw.binder, size, line, look, values, press)
        }
        Some(project) => {
            let (layers, rooms) = status_layers(model);
            let mut values = WorkStatusBarValues {
                project: project.title.clone().into(),
                cards: crate::cards::card_count(project),
                theme: draw.applied.theme.clone().into(),
                mode: draw.applied.mode.clone().into(),
                settings_key: shortcut_hint("core.settings.open").into(),
                layers: Vec::new(),
                folds: Vec::new(),
                rooms,
            };
            // The layer buttons take the room that the other items of the bar leave, in the steps of the overflow
            // ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow drawing).
            let measure = crate::layer_overflow_draw::Measure { window, look };
            let others = crate::layer_overflow_draw::others(&measure, &values);
            let (drawn, folds) = crate::layer_overflow_draw::drawn_status(
                &measure,
                crate::layer_overflow_draw::width_of(width),
                &others,
                layers,
                &values.rooms,
            );
            values.layers = drawn;
            values.folds = crate::layer_overflow_draw::fold_items(&folds);
            *draw.status_folds.borrow_mut() = folds;
            work_status_bar(draw.binder, size, line, look, values, press)
        }
    }
}
