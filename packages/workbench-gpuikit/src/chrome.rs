//! The chrome bar and the status bar of a window ([window tools](../../../docs/spec/external-sidebars.md#window-tools),
//! [status bar](../../../docs/spec/external-sidebars.md#status-bar)): the page composes them from the title bar and bar components.

use gpui_kit::{IntoElement, Pixels, px};
use serde_json::json;

use crate::{
    components_bars::{StatusBar, StatusButton, StatusSpacer, StatusText},
    components_chrome::{
        Bell, ChromeAct, ChromeBar, ChromeBarAdd, ChromeBrand, ChromeSwitch, ChromeToolSeparator,
        SettingsChip,
    },
    components_rename::RenameField,
    components_tabs::{BarTab, TabClose, TabKind},
    declarations::declarations,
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

/// chrome_bar draws the bar of the window, width wide: the brand, the tabs of the projects of the window with the button that adds
/// one while the work is in front, the chip of the open settings tab, and the tools of the screen in front with the bell last. Each
/// window sidebar switch shows the applied value of its side and writes its negation to the scope that the value comes from.
pub fn chrome_bar(draw: &Draw, width: Pixels) -> impl IntoElement {
    let model = draw.model;
    let look = draw.frame;
    let screen = model.screen();
    let mut bar = ChromeBar::new(
        draw.binder,
        "core.chrome.bar",
        (width, px(model.controls_width)),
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
    if screen != Screen::Home {
        for id in &model.open {
            let Some(project) = model.project(id) else {
                continue;
            };
            if renamed(draw, "project", &project.id) {
                bar = bar.tab(rename_field(draw));
                continue;
            }
            bar = bar.tab(
                BarTab::new(
                    draw.binder,
                    "core.project-tab",
                    project.id.clone(),
                    project.title.clone(),
                    TabKind::Project,
                    look,
                )
                .on(model.shown.as_deref() == Some(project.id.as_str()))
                .activity(
                    "core.activity.project",
                    model.project_activity(&project.id).map(str::to_string),
                )
                .on_press(draw.press("core.project.activate", json!({"id": project.id})))
                .on_rename(draw.press(
                    "core.rename.begin",
                    json!({"kind": "project", "id": project.id}),
                ))
                .close(TabClose {
                    name: "core.project-tab.close".into(),
                    label: "닫기".into(),
                    press: draw.press("core.project.close", json!({"id": project.id})),
                }),
            );
        }
        bar = bar.tab(
            ChromeBarAdd::new(draw.binder, "core.project-tab.add", "+", "project", look)
                .on_press(draw.press("core.projects.browse", json!({}))),
        );
    }
    if model.settings.open {
        bar = bar.chip(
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
            bar = bar.tool(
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
        bar = bar.tool(ChromeToolSeparator::new(look));
    }
    if screen != Screen::Settings {
        bar = bar.tool(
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
    bar.tool(
        Bell::new(
            draw.binder,
            "core.chrome.notices",
            (model.notices.unread(), model.notices.problems()),
            look,
        )
        .open(model.notices.open)
        .on_press(draw.press("core.notices.toggle", json!({}))),
    )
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
pub fn rename_field(draw: &Draw) -> RenameField {
    let look = draw.frame;
    RenameField::new(
        draw.binder,
        "core.rename.input",
        draw.fields.rename.state(),
        (
            look.length("bar-tab-root-w"),
            look.text("text-control-at-base"),
        ),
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

/// status_key_hint is the key hint at the end of the status bar of the work screen: the key of `core.settings.open` in the key text of
/// the platform and ` 설정`, or none while that key is empty
/// ([status bar](../../../docs/spec/external-sidebars.md#status-bar)).
pub fn status_key_hint() -> Option<String> {
    let key = shortcut_hint("core.settings.open");
    (!key.is_empty()).then(|| format!("{key} 설정"))
}

/// status_bar draws the status bar of the window, width by height: on the project home the counts of the projects and the button
/// for a new window, on the work screen the entry back to the project home, the project, the count of its cards and the theme.
pub fn status_bar(draw: &Draw, width: Pixels, height: Pixels) -> impl IntoElement {
    let model = draw.model;
    let look = draw.frame;
    let p = look.palette;
    let line = p.bw;
    match model.opened().filter(|_| model.screen() != Screen::Home) {
        None => {
            let open = model.open.len();
            let mut bar =
                StatusBar::new(draw.binder, "core.home.status", (width, height), line, look)
                    .part(
                        StatusText::new(format!("프로젝트 {}", model.projects.len()), p.fg3, look)
                            .named(draw.binder, "core.home.status.projects"),
                    )
                    .part(StatusText::new("·", p.fg3, look))
                    .part(
                        StatusText::new(format!("열림 {open}"), p.fg3, look)
                            .named(draw.binder, "core.home.status.open"),
                    );
            // The counts of the plugins show once the window has read them.
            if let Some(Ok(counts)) = model.plugin_counts() {
                bar = bar.part(
                    StatusText::new(counts.line(), p.fg3, look)
                        .named(draw.binder, "core.home.status.plugins"),
                );
            }
            if model.opened().is_some() {
                bar = bar.part(
                    StatusButton::new(
                        draw.binder,
                        "core.home.status.back",
                        "← 작업 화면으로",
                        p.fg2,
                        look,
                    )
                    .on_press(draw.press("core.home.back", json!({}))),
                );
            }
            bar.part(StatusSpacer).part(
                StatusButton::new(draw.binder, "core.home.status.new", "+ 새 창", p.fg2, look)
                    .on_press(draw.press("core.window.new", json!({}))),
            )
        }
        Some(project) => {
            let cards = crate::cards::card_count(project);
            let bar = StatusBar::new(draw.binder, "core.statusbar", (width, height), line, look)
                .part(
                    StatusButton::new(draw.binder, "core.statusbar.home", "홈", p.fg2, look)
                        .on_press(draw.press("core.home.show", json!({}))),
                )
                .part(
                    StatusText::new(project.title.clone(), p.fg3, look)
                        .named(draw.binder, "core.statusbar.project"),
                )
                .part(
                    StatusText::new(format!("카드 {cards}"), p.fg3, look)
                        .named(draw.binder, "core.statusbar.cards"),
                )
                .part(
                    StatusText::new(
                        format!("{} · {}", draw.applied.theme, draw.applied.mode),
                        p.fg3,
                        look,
                    )
                    .named(draw.binder, "core.statusbar.theme"),
                )
                .part(StatusSpacer);
            // The key hint of the settings ends the bar as a text item, which is no element.
            match status_key_hint() {
                Some(hint) => bar.part(StatusText::new(hint, p.fg3, look)),
                None => bar,
            }
        }
    }
}
