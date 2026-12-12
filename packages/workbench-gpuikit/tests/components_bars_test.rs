//! The status bar and its items in a window of the GPUI test platform: the bar is a group of its size, a named text is an element,
//! the button runs its press, and the spacer moves the items after it to the end of the bar.

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{IntoElement, ParentElement, TestAppContext, base::test_support, px};
use soksak_workbench_gpuikit::{
    binder::Press,
    components_bars::{
        StatusBar, StatusButton, StatusSpacer, StatusText, WorkStatusBarValues, work_status_bar,
    },
    components_spec::SpecLength,
    declarations::declarations,
    shortcuts::shortcut_hint,
};
use window::{draw, frame_look, named, press};

#[gpui_kit::test]
fn a_status_bar_holds_its_items_from_both_ends(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(0));
    let pressed: Press = {
        let seen = seen.clone();
        Rc::new(move |_, _| *seen.borrow_mut() += 1)
    };
    let look = frame_look(1.);
    let height = declarations().length("statusbar-h");
    let (binder, _, cx) = draw(app, (0, 600.), move |binder, _| {
        let p = look.palette;
        vec![
            StatusBar::new(binder, "core.statusbar", (SpecLength::Px(600.), SpecLength::Px(f32::from(height))), p.bw, look)
                .child(StatusText::new("core", p.fg2, look).named(binder, "core.statusbar.project"))
                .child(StatusText::new("·", p.muted, look))
                .child(StatusSpacer)
                .child(
                    StatusButton::new(binder, "core.statusbar.theme", "midnight", p.fg2, look)
                        .on_press(pressed.clone()),
                )
                .into_any_element(),
        ]
    });
    let bars = named(&binder, "core.statusbar");
    assert_eq!(bars[0].role, Some("group"));
    let bar = bars[0].bounds.unwrap();
    assert_eq!((bar.size.width, bar.size.height), (px(600.), height));
    let branch = named(&binder, "core.statusbar.project")[0].bounds.unwrap();
    assert_eq!(
        branch.origin.x - bar.origin.x,
        declarations().length("statusbar-pad"),
        "the first item stands at the padding of the bar"
    );
    assert_eq!(
        branch.size.height,
        look.line(declarations().length("statusbar-text"))
    );
    assert_eq!(
        named(&binder, "core.statusbar.project")[0]
            .facts
            .text
            .as_deref(),
        Some("core")
    );
    let notices = named(&binder, "core.statusbar.theme");
    assert_eq!(notices[0].role, Some("button"));
    assert_eq!(
        (notices[0].facts.text.as_deref(), notices[0].facts.disabled),
        (Some("midnight"), Some(false))
    );
    assert_eq!(
        bar.right() - notices[0].bounds.unwrap().right(),
        declarations().length("statusbar-pad"),
        "the spacer moves the button to the end of the bar"
    );
    press(cx, &notices[0]);
    assert_eq!(*seen.borrow(), 1);
}

/// The status bar of the work screen is the bar workStatusBar of `docs/spec/components/status.json`: the entry of the home label (element core.statusbar.home) runs
/// `core.home.show`, the project, the cards and the theme are named texts, and the key hint of the settings, the key of
/// `core.settings.open` in the key text of the platform and the settings label (with a leading space), ends the bar as a text item after the spacer (F1987-7.05,
/// [status bar](../../../docs/spec/external-sidebars.md#status-bar)).
#[gpui_kit::test]
fn the_work_status_bar_is_the_bar_of_its_spec(app: &mut TestAppContext) {
    let key = shortcut_hint("core.settings.open");
    assert!(
        !key.is_empty(),
        "shortcuts.json gives core.settings.open a key"
    );
    let commands = Rc::new(RefCell::new(Vec::<String>::new()));
    let look = frame_look(1.);
    let height = declarations().length("statusbar-h");
    let (binder, _, cx) = draw(app, (0, 600.), {
        let commands = commands.clone();
        move |binder, _| {
            let values = WorkStatusBarValues {
                project: "core".into(),
                cards: 2,
                theme: "midnight".into(),
                mode: "dark".into(),
                settings_key: shortcut_hint("core.settings.open").into(),
                layers: Vec::new(),
                folds: Vec::new(),
                rooms: Vec::new(),
            };
            let commands = commands.clone();
            let press = move |command: &str| -> Press {
                let (commands, command) = (commands.clone(), command.to_string());
                Rc::new(move |_, _| commands.borrow_mut().push(command.clone()))
            };
            let size = (SpecLength::Px(600.), SpecLength::Px(f32::from(height)));
            vec![
                work_status_bar(binder, size, look.palette.bw, look, values, press)
                    .into_any_element(),
            ]
        }
    });
    let text = |name: &str| named(&binder, name)[0].facts.text.clone();
    assert_eq!(text("core.statusbar.project").as_deref(), Some("core"));
    assert_eq!(text("core.statusbar.cards").as_deref(), Some("카드 2"));
    assert_eq!(
        text("core.statusbar.theme").as_deref(),
        Some("midnight · dark")
    );
    press(cx, &named(&binder, "core.statusbar.home")[0]);
    assert_eq!(*commands.borrow(), vec!["core.home.show".to_string()]);
    let texts = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
    });
    let hint = format!("{key} 설정");
    let last = texts.iter().max_by(|a, b| {
        a.bounds()
            .origin
            .x
            .partial_cmp(&b.bounds().origin.x)
            .unwrap()
    });
    assert_eq!(
        last.map(|snapshot| snapshot.text()),
        Some(hint.as_str()),
        "the key hint does not end the bar"
    );
}
