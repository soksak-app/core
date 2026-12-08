//! The notice components in a window of the GPUI test platform: the panel of the center keeps its declared width, and its head
//! button, its entry, its filter segment, its text buttons, its turning ring and the notice line of a card record their names, roles
//! and params and run their press ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{App, Context, IntoElement, ParentElement, Render, TestAppContext, Window, div, px};
use serde_json::json;
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{Icon, Look, Palette, read_font_families},
    components_binder::Root,
    components_notice::{
        FilterChoice, HeadButton, NoticeText, NoticeTextLook, Section, notice_bar,
        notice_card_line, notice_chip, notice_column, notice_entry, notice_filters,
        notice_head_button, notice_heading, notice_icon, notice_meta_row, notice_panel,
        notice_ring, notice_scroll, notice_text_button, notice_text_look, notice_title_text,
    },
    declarations::declarations,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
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
                        Section::Head,
                        [div()
                            .child(notice_heading(&look, "Notices"))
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
                        Some(look.palette.focus),
                        self.press("entry"),
                        notice_column([notice_title_text(&look, "The build ended.")]),
                    ))]),
            ))
            .child(notice_card_line(
                binder,
                &look,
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
            .child(notice_ring(binder, &look, "n1"))
            .child(notice_meta_row([notice_chip(&look, "build")]))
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

/// A notice icon is the declared icon of `workbench.json` on the box 24 with the stroke width icon-stroke, as the page workbench draws
/// the icons of the notices (`.notice-center__mark svg` and the other notice icons of `app.css`).
#[test]
fn a_notice_icon_is_the_declared_icon_on_the_box_24_with_the_icon_stroke() {
    let look = look();
    let size = declarations().length("notice-glyph");
    for name in ["bell", "notice-read", "close"] {
        assert_eq!(
            notice_icon(name, size, look.palette.muted),
            Icon::new(name, size, look.palette.muted).drawn("24", "icon-stroke"),
            "{name}"
        );
    }
}

/// The text pieces of the center draw the look of the `.notice-center` rules of the page (`packages/workbench/app.css`): the head
/// title at notice-title-size and weight 650, a group label in fg3 at the caption size and weight 650, an entry title at the small
/// size and weight 600, an entry text in fg2 at the small size, the time in the mono font in fg3 at notice-src-size, the source chip
/// in the mono font in fg2 at notice-src-size on bg4, the foot and the empty state muted at the caption size, and the quiet label in
/// fg2 at the caption size.
#[test]
fn the_notice_texts_draw_the_look_of_the_page() {
    let look = look();
    let p = look.palette;
    let declared = declarations();
    let caption = Some(look.text("text-caption-at-base"));
    let small = Some(look.text("text-small-at-base"));
    let src = Some(declared.length("notice-src-size"));
    let text = |size, weight, color, mono, fill| NoticeTextLook {
        size,
        weight,
        color,
        mono,
        fill,
    };
    let want = [
        (
            NoticeText::Heading,
            text(
                Some(declared.length("notice-title-size")),
                Some(650.),
                p.fg,
                false,
                None,
            ),
        ),
        (
            NoticeText::Group,
            text(caption, Some(650.), p.fg3, false, None),
        ),
        (
            NoticeText::Title,
            text(small, Some(600.), p.fg, false, None),
        ),
        (NoticeText::Body, text(small, None, p.fg2, false, None)),
        (NoticeText::Time, text(src, None, p.fg3, true, None)),
        (
            NoticeText::Source,
            text(src, None, p.fg2, true, Some(p.bg4)),
        ),
        (NoticeText::Foot, text(caption, None, p.muted, false, None)),
        (NoticeText::Empty, text(caption, None, p.muted, false, None)),
        (NoticeText::Quiet, text(caption, None, p.fg2, false, None)),
    ];
    for (part, want) in want {
        assert_eq!(notice_text_look(&look, part), want, "{part:?}");
    }
}
