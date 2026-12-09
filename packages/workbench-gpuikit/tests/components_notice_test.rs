//! The notice components in a window of the GPUI test platform: the panel of the center keeps its declared width, and its head
//! button, its entry, its filter segment, its text buttons, its turning ring and the notice line of a card record their names, roles
//! and params and run their press ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{App, Context, IntoElement, ParentElement, Render, TestAppContext, Window, div, px};
use serde_json::json;
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{FrameLook, Icon, Look, Palette, read_font_families},
    components_binder::Root,
    components_notice::{
        FilterChoice, HeadButton, NoticeButton, NoticeButtonLook, NoticeEntryTitle,
        NoticeFilterLook, NoticeHeading, NoticeLine, NoticeMeta, NoticeSource, NoticeUnreadDot,
        Section, notice_bar, notice_button_look, notice_card_line, notice_column, notice_entry,
        notice_filter_look, notice_filters, notice_head_button, notice_icon, notice_kind_color,
        notice_line, notice_panel, notice_ring, notice_scroll, notice_text_button,
    },
    declarations::declarations,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

/// frame is the frame look of look at the frame factor 1, the look of the text pieces of the center.
fn frame(look: &Look) -> FrameLook {
    FrameLook {
        palette: look.palette,
        size: look.size,
        frame: 1.,
    }
}

struct Notices {
    binder: Rc<Binder>,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Notices {
    fn press(&self, entry: &'static str) -> Press {
        let log = self.log.clone();
        Rc::new(move |_: &mut Window, _: &mut App| log.borrow_mut().push(entry))
    }
}

impl Render for Notices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let head = |name: &'static str, disabled: bool| HeadButton {
            name: name.into(),
            label: name.into(),
            icon: "notice-read".into(),
            disabled,
            tool: None,
        };
        Root::new(binder.clone())
            .child(notice_panel(
                binder,
                &look,
                false,
                px(30.),
                px(600.),
                notice_scroll([div()
                    .child(notice_bar(
                        &look,
                        Section::Head,
                        [div()
                            .child(NoticeHeading::new("Notices", frame(&look)))
                            .child(notice_head_button(
                                binder,
                                &look,
                                head("core.notices.read-all", false),
                                self.press("read"),
                            ))
                            .child(notice_head_button(
                                binder,
                                &look,
                                head("core.notices.clear", true),
                                self.press("clear"),
                            ))],
                    ))
                    .child(notice_entry(
                        binder,
                        &look,
                        "n1",
                        false,
                        Some(NoticeUnreadDot::new("info", frame(&look))),
                        self.press("entry"),
                        notice_column([NoticeEntryTitle::new("The build ended.", frame(&look))]),
                    ))]),
                None,
            ))
            .child(notice_card_line(
                binder,
                &look,
                "a",
                Some(look.palette.warn),
                "The disk is almost full.",
                div(),
                Vec::new(),
            ))
    }
}

#[test]
fn the_center_keeps_its_width_and_its_controls_record_their_roles_and_press() {
    let binder = Rc::new(Binder::default());
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Notices {
        binder: binder.clone(),
        log: log.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    let find = |name: &str| {
        tree.iter()
            .find(|element| element.name == name)
            .unwrap_or_else(|| panic!("the tree holds no {name}"))
    };
    let declared = declarations();
    let panel = find("core.notices.panel");
    assert_eq!(panel.role, Some("group"));
    let bounds = panel.bounds.expect("the panel has no bounds");
    assert_eq!(bounds.size.width, declared.length("notice-center-w"));
    assert_eq!(bounds.origin.y, px(30.));
    assert_eq!(
        bounds.size.height,
        declared.length("notice-center-max-h").min(px(600.))
    );

    let line = find("core.card.notice");
    assert_eq!(line.role, Some("status"));
    assert_eq!(
        line.bounds.map(|bounds| bounds.size.height),
        Some(declared.length("notice-line-h"))
    );
    assert!(line.press.is_none(), "the notice line takes a press");

    let clear = find("core.notices.clear");
    assert_eq!(clear.role, Some("button"));
    assert!(
        clear.press.is_none(),
        "a disabled head button takes a press"
    );
    for name in ["core.notices.read-all", "core.notices.entry"] {
        let element = find(name);
        assert_eq!(element.role, Some("button"), "{name} is no button");
        let press = element.press.clone().expect("a control has no press");
        cx.update(|window, cx| press(window, cx));
    }
    assert_eq!(*log.borrow(), ["read", "entry"]);
    let facts = |name: &str| (find(name).facts.text.clone(), find(name).facts.disabled);
    assert_eq!(
        facts("core.notices.read-all"),
        (Some(String::new()), Some(false))
    );
    assert_eq!(
        facts("core.notices.clear"),
        (Some(String::new()), Some(true)),
        "a disabled head button does not act"
    );
    assert_eq!(facts("core.notices.entry").1, Some(false));
    assert_eq!(
        facts("core.card.notice").0.as_deref(),
        Some("The disk is almost full.")
    );
}

struct Bar {
    binder: Rc<Binder>,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let press = |entry: &'static str| -> Press {
            let log = self.log.clone();
            Rc::new(move |_: &mut Window, _: &mut App| log.borrow_mut().push(entry))
        };
        let choice = |filter: &'static str, text: &'static str| FilterChoice {
            filter: filter.into(),
            text: text.into(),
            press: press(filter),
        };
        Root::new(binder.clone())
            .child(notice_filters(
                binder,
                &look,
                vec![choice("all", "All 2"), choice("problems", "Problems 1")],
                "problems",
            ))
            .child(notice_text_button(
                binder,
                &look,
                NoticeButton::Clear,
                "core.notices.clear",
                json!({"group": "today"}),
                "Clear",
                press("clear"),
            ))
            .child(notice_head_button(
                binder,
                &look,
                HeadButton {
                    name: "core.notices.settings".into(),
                    label: "Settings".into(),
                    icon: "settings".into(),
                    disabled: false,
                    tool: Some(px(16.)),
                },
                press("settings"),
            ))
            .child(notice_ring(binder, &look, "n1", false))
            .child(NoticeMeta::new(frame(&look)).child(NoticeSource::new("build", frame(&look))))
    }
}

#[test]
fn the_filter_segment_the_text_buttons_and_the_ring_record_their_names_and_params() {
    let binder = Rc::new(Binder::default());
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();
    // The source chip draws in the font stack of mono-system, so the font families of the text system are read first, as the shell
    // of a window reads them before a component draws.
    app.update(|cx| read_font_families(cx));
    let (_, cx) = app.add_window_view(|_, _| Bar {
        binder: binder.clone(),
        log: log.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    let filters: Vec<_> = tree
        .iter()
        .filter(|element| element.name == "core.notices.filter")
        .collect();
    let facts: Vec<_> = filters
        .iter()
        .map(|element| {
            (
                element.role,
                element.facts.text.clone(),
                element.facts.params.clone(),
            )
        })
        .collect();
    assert_eq!(
        facts,
        [
            (
                Some("radio"),
                Some("All 2".to_string()),
                Some(json!({"filter": "all"}))
            ),
            (
                Some("radio"),
                Some("Problems 1".to_string()),
                Some(json!({"filter": "problems"}))
            ),
        ]
    );
    let find = |name: &str| {
        tree.iter()
            .find(|element| element.name == name)
            .unwrap_or_else(|| panic!("the tree holds no {name}"))
    };
    let clear = find("core.notices.clear");
    assert_eq!(
        (
            clear.role,
            clear.facts.text.as_deref(),
            clear.facts.params.clone()
        ),
        (
            Some("button"),
            Some("Clear"),
            Some(json!({"group": "today"}))
        )
    );
    let ring = find("core.notices.ring");
    assert_eq!(ring.role, Some("img"));
    assert!(ring.press.is_none(), "the ring runs no command");
    for name in [
        "core.notices.filter",
        "core.notices.clear",
        "core.notices.settings",
    ] {
        let press = find(name).press.clone().expect("a control has no press");
        cx.update(|window, cx| press(window, cx));
    }
    assert_eq!(*log.borrow(), ["all", "clear", "settings"]);
}

/// A notice icon is the declared icon of `workbench.json` in its box at the named stroke icon, as the page workbench draws the icons of
/// the notices (`.notice-center__mark svg` and the other notice icons of `app.css`).
#[test]
fn a_notice_icon_is_the_declared_icon_on_the_box_24_with_the_icon_stroke() {
    let look = look();
    let size = declarations().length("notice-glyph");
    for name in ["bell", "notice-read", "close"] {
        assert_eq!(
            notice_icon(name, size, look.palette.muted),
            Icon::new(name, size, look.palette.muted).drawn("icon"),
            "{name}"
        );
    }
}

/// The filters of the center draw the look of the page rule `.notice-center__filters button` (`packages/workbench/app.css`): no box
/// around the group, no fill and no inset, and each choice without a fill, muted, the checked one in fg at weight 600. No design file
/// draws the notice filters, so the page is the reference (F2011-3).
#[test]
fn the_notice_filters_draw_the_look_of_the_page() {
    let look = look();
    let p = look.palette;
    for (on, ink, weight) in [(true, p.fg, Some(600.)), (false, p.muted, None)] {
        assert_eq!(
            notice_filter_look(&look, on),
            NoticeFilterLook {
                group_fill: None,
                group_inset: px(0.),
                fill: None,
                ink,
                weight,
            },
            "on {on}"
        );
    }
}

/// The center draws the lines and the text buttons of the page (`packages/workbench/app.css`, F2011-4): the border of its panel in
/// line2 (`.notice-center`), a line in rule under the filter row and above each entry and the foot (`.notice-center__filters`,
/// `.notice-center__entry`, `.notice-center__foot`), the clear button of a group in fg3 at the caption size and weight 650
/// (`.notice-center__label button`), the clear-all button in rail at the caption size (`.notice-center__foot button`), and an action
/// in focus at the small size and weight 600 (`.toast__action`), none of which changes under the pointer.
#[test]
fn the_notice_lines_and_text_buttons_draw_the_look_of_the_page() {
    let look = look();
    let p = look.palette;
    for (line, color) in [
        (NoticeLine::Panel, p.line2),
        (NoticeLine::Filters, p.rule),
        (NoticeLine::Entry, p.rule),
        (NoticeLine::Foot, p.rule),
    ] {
        assert_eq!(notice_line(&look, line), Some(color), "{line:?}");
    }
    let caption = look.text("text-caption-at-base");
    for (button, want) in [
        (
            NoticeButton::Clear,
            NoticeButtonLook {
                size: caption,
                weight: Some(650.),
                color: p.fg3,
                hover: None,
            },
        ),
        (
            NoticeButton::ClearAll,
            NoticeButtonLook {
                size: caption,
                weight: None,
                color: p.rail,
                hover: None,
            },
        ),
        (
            NoticeButton::Action,
            NoticeButtonLook {
                size: look.text("text-small-at-base"),
                weight: Some(600.),
                color: p.focus,
                hover: None,
            },
        ),
    ] {
        assert_eq!(notice_button_look(&look, button), want, "{button:?}");
    }
}

/// The mark of a kind draws its color token: success, warning and error in their tokens, and info and progress, the turning ring
/// included, in the rail accent ([notices](../../../docs/spec/notifications.md#notices),
/// [host contract](../../../docs/spec/host-contract.md)).
#[test]
fn the_mark_of_each_kind_draws_its_token_and_info_and_progress_the_rail() {
    let p = look().palette;
    assert_eq!(notice_kind_color(&p, "success"), p.ok);
    assert_eq!(notice_kind_color(&p, "warning"), p.warn);
    assert_eq!(notice_kind_color(&p, "error"), p.no);
    assert_eq!(notice_kind_color(&p, "info"), p.rail);
    assert_eq!(notice_kind_color(&p, "progress"), p.rail);
}
