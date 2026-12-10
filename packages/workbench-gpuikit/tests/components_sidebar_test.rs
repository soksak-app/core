//! The components of the sidebars draw their objects at the measures of their look and record each element of a declared element
//! name with its role ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set),
//! [sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)).

#[path = "support/fonts.rs"]
mod fonts;
#[path = "support/frame.rs"]
mod frame;

use std::{cell::Cell, rc::Rc};

use frame::{draw, draw_in, find, rect};
use gpui_kit::{
    Bounds, InteractiveElement, IntoElement, ParentElement, Styled, div, hsla, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Palette},
    components_bars::StatusSpacer,
    components_binder::Bound,
    components_cards::CardStatusText,
    components_notice::{NoticeCardAction, NoticeCardClose, NoticeCardLine},
    components_sidebar::{
        CardSurface, SetInsets, SidebarFold, SidebarFoldHold, SidebarHead, SidebarHeadLayout, SidebarWindow,
        SidebarHeadOrder, SidebarHeadTitle, SidebarLook, SidebarSectionHeader, SidebarSectionName,
        SidebarSection, SidebarStatus, SidebarTab, SidebarTabStrip, hidden_section_header,
        hidden_set, hidden_status, sidebar_edge_absent, sidebar_edge_button, sidebar_named_set,
    },
    components_spec::SpecLength,
    declarations::declarations,
};

/// frame_look is the frame look of the theme midnight in the dark scheme at the base text size and the frame factor 1.
fn frame_look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: declarations().number("text-base"),
        frame: 1.,
    }
}

/// look is the sidebar look of frame_look.
fn look() -> SidebarLook {
    SidebarLook::declared(&frame_look())
}

/// counted returns a press handler that counts its runs in count.
fn counted(count: &Rc<Cell<usize>>) -> Press {
    let count = count.clone();
    Rc::new(move |_, _| count.set(count.get() + 1))
}

#[test]
fn the_head_of_a_window_sidebar_is_a_status_row_of_the_head_height_with_its_fold_button() {
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let (binder, mut cx) = draw(move |binder| {
        div()
            .w(px(200.))
            .child(
                SidebarHead::new(binder, "core.sidebar.head", "", "left", frame_look()).children([
                    SidebarHeadOrder::new("2", frame_look()).into_any_element(),
                    SidebarHeadTitle::new("왼쪽", frame_look()).into_any_element(),
                    SidebarHeadLayout::new("탭", frame_look()).into_any_element(),
                    StatusSpacer.into_any_element(),
                    SidebarFoldHold::new("left", true, frame_look())
                        .part(
                            SidebarFold::new(
                                binder,
                                "core.sidebar.fold",
                                "왼쪽 창 사이드바 숨기기",
                                "card-close",
                                "left",
                                frame_look(),
                            )
                            .on_press(press.clone()),
                        )
                        .into_any_element(),
                ]),
            )
            .into_any_element()
    });
    let head = find(&binder, "core.sidebar.head", 0);
    assert_eq!(head.role, Some("status"));
    assert_eq!(
        rect(&head),
        Bounds::new(point(px(0.), px(0.)), size(px(200.), px(28.)))
    );
    let fold = find(&binder, "core.sidebar.fold", 0);
    assert_eq!(fold.role, Some("button"));
    assert_eq!(
        (fold.facts.text.as_deref(), fold.facts.disabled),
        (Some("왼쪽 창 사이드바 숨기기"), Some(false)),
        "the fold control is named by its label and draws an icon"
    );
    // The fold control stands at the end of the head, inside its side padding, and is centered in the head height.
    assert_eq!(
        rect(&fold),
        Bounds::new(point(px(200. - 10. - 18.), px(5.)), size(px(18.), px(18.)))
    );
    cx.press(&fold);
    assert_eq!(presses.get(), 1);
}

#[test]
fn a_hidden_fold_hold_draws_no_fold_and_an_absent_control_keeps_its_press() {
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let (binder, mut cx) = draw(move |binder| {
        // A hold of a fold outside a hovered card draws nothing (sidebarFoldHold of the spec); its caller records the fold without an
        // area, as the absent edge here.
        div()
            .child(
                SidebarFoldHold::new("left", false, frame_look()).part(
                    SidebarFold::new(
                        binder,
                        "core.sidebar.fold",
                        "왼쪽 창 사이드바 숨기기",
                        "card-close",
                        "left",
                        frame_look(),
                    )
                    .on_press(press.clone()),
                ),
            )
            .child(sidebar_edge_absent(binder, press.clone()))
            .into_any_element()
    });
    assert!(
        binder
            .tree()
            .iter()
            .all(|element| element.name != "core.sidebar.fold"),
        "a hidden hold draws its fold"
    );
    let edge = find(&binder, "core.sidebar.edge", 0);
    assert_eq!(edge.bounds, None, "the absent edge has bounds");
    assert_eq!(edge.role, Some("button"));
    cx.press(&edge);
    assert_eq!(presses.get(), 1);
}

/// card draws a window sidebar card of 200 by 300 whose head shows its fold under the hover of the card, or records it without an area.
fn card(binder: &Rc<Binder>, press: Press) -> gpui_kit::AnyElement {
    let inner = binder.clone();
    CardSurface::new(
        binder,
        "left",
        Bounds::new(point(px(0.), px(0.)), size(px(200.), px(300.))),
        1.,
        6.,
        &look(),
        move |hovered| {
            let fold = if hovered {
                SidebarFoldHold::new("left", true, frame_look())
                    .part(
                        SidebarFold::new(
                            &inner,
                            "core.sidebar.fold",
                            "왼쪽 창 사이드바 숨기기",
                            "card-close",
                            "left",
                            frame_look(),
                        )
                        .on_press(press),
                    )
                    .into_any_element()
            } else {
                Bound::absent(inner.clone(), "core.sidebar.fold")
                    .item("left")
                    .role("button")
                    .on_press(press)
                    .into_any_element()
            };
            SidebarHead::new(
                &inner,
                "core.sidebar.head",
                "왼쪽 창 사이드바",
                "left",
                frame_look(),
            )
            .children([StatusSpacer.into_any_element(), fold])
            .into_any_element()
        },
        [],
    )
    .into_any_element()
}

#[test]
fn the_fold_of_a_card_shows_under_the_hover_of_the_card_and_draws_again_without_a_panic() {
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let (binder, mut cx) = draw(move |binder| card(binder, press.clone()));
    let hidden = find(&binder, "core.sidebar.fold", 0);
    assert_eq!(
        hidden.bounds, None,
        "the fold shows without the pointer over the card"
    );
    // The pointer over the card shows the fold in the next frame, and the frames after it draw it again (F1987-35.30).
    cx.hover(point(px(100.), px(150.)));
    cx.hover(point(px(101.), px(150.)));
    let fold = find(&binder, "core.sidebar.fold", 0);
    assert!(
        fold.bounds.is_some_and(|bounds| bounds.size.width > px(0.)),
        "the fold does not show under the pointer: {:?}",
        fold.bounds
    );
    cx.press(&fold);
    assert_eq!(presses.get(), 1);
}

#[test]
fn a_named_set_stands_inside_its_insets_and_holds_its_sections_with_their_headers() {
    let look = look();
    let (binder, mut cx) = draw(move |binder| {
        sidebar_named_set(
            binder,
            "left",
            180.,
            300.,
            SetInsets {
                top: 1.,
                right: 0.,
                bottom: 0.,
                left: 4.,
            },
            [SidebarSection::new(
                binder,
                "core.sidebar.section",
                "파일",
                "left/files",
                (SpecLength::Content, SpecLength::Content),
                look.frame,
            )
            .children([SidebarSectionHeader::new(
                    binder,
                    "core.sidebar.section.header",
                    "파일",
                    "left/files",
                    look.frame,
                )
                .child(SidebarSectionName::new(
                    binder,
                    "core.sidebar.section.name",
                    "파일",
                    "left/files",
                    look.frame,
                ))])],
        )
        .into_any_element()
    });
    let set = find(&binder, "core.sidebar", 0);
    assert_eq!(set.role, None);
    assert_eq!(
        rect(&set),
        Bounds::new(point(px(4.), px(1.)), size(px(180.), px(300.)))
    );
    let section = find(&binder, "core.sidebar.section", 0);
    assert_eq!(rect(&section).size.width, px(180.));
    // A section is a group named by its section, and its caption row is a list item of the same name, as the page and mygo name
    // them.
    assert_eq!(
        (section.role, section.facts.text.as_deref()),
        (Some("group"), Some("파일"))
    );
    let header = find(&binder, "core.sidebar.section.header", 0);
    assert_eq!(
        (header.role, header.facts.text.as_deref()),
        (Some("listitem"), Some("파일"))
    );
    // The caption row is the generated sidebarSectionHeader: the padding u-3 above, the loose line line-loose-caption (size-caption
    // times 1.5 on the whole pixel) and the padding u-1 below, 6 + 16 + 2 at the base size, which the layout of the set reads as
    // section_cap_h.
    assert_eq!(crate::look().section_cap_h, 6. + 16. + 2.);
    cx.assert_size(rect(&header).size.height, crate::look().section_cap_h);
    let name = find(&binder, "core.sidebar.section.name", 0);
    assert_eq!(rect(&name).origin.x, px(4. + 8.));
    assert_eq!(name.facts.text.as_deref(), Some("파일"));
}

#[test]
fn a_folded_set_records_its_elements_without_bounds() {
    let (binder, _cx) = draw(move |binder| {
        hidden_set(
            binder,
            "left",
            [
                hidden_section_header(binder, "left/files").into_any_element(),
                hidden_status(binder).into_any_element(),
            ],
        )
        .into_any_element()
    });
    let names: Vec<_> = binder
        .tree()
        .iter()
        .map(|element| {
            (
                element.name.to_string(),
                element.bounds.is_none(),
                element.role,
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("core.sidebar".to_string(), true, None),
            (
                "core.sidebar.section.header".to_string(),
                true,
                Some("listitem")
            ),
            ("core.card.sidebar.status".to_string(), true, Some("status")),
        ]
    );
}

#[test]
fn the_chips_of_a_tabs_set_wrap_in_a_tablist_and_each_chip_is_a_tab_with_its_press() {
    let look = look();
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let (binder, mut cx) = draw(move |binder| {
        div()
            .flex()
            .flex_col()
            .w(px(160.))
            .child(
                SidebarTabStrip::new(binder, "core.sidebar.tabs", "left", look.frame).children(
                    ["파일", "검색"]
                        .into_iter()
                        .enumerate()
                        .map(|(index, name)| {
                            SidebarTab::new(
                                binder,
                                "core.sidebar.section.tab",
                                name,
                                format!("left/{index}"),
                                index == 0,
                                false,
                                look.frame,
                            )
                            .on_press(press.clone())
                        }),
                ),
            )
            .into_any_element()
    });
    let strip = find(&binder, "core.sidebar.tabs", 0);
    assert_eq!(strip.role, Some("tablist"));
    // The strip is as high as its rows of chips, one row here.
    assert_eq!(
        rect(&strip),
        Bounds::new(point(px(0.), px(0.)), size(px(160.), px(15. + 2.)))
    );
    let first = rect(&find(&binder, "core.sidebar.section.tab", 0));
    let second = find(&binder, "core.sidebar.section.tab", 1);
    assert_eq!(second.role, Some("tab"));
    assert_eq!(
        (second.facts.text.as_deref(), second.facts.disabled),
        (Some("검색"), Some(false))
    );
    // The chips stand the tab gap apart on one line.
    assert_eq!(
        rect(&second).origin.x,
        first.origin.x + first.size.width + px(4.)
    );
    assert_eq!(rect(&second).origin.y, first.origin.y);
    // A chip is its line, the whole points of 10.5 x 1.45, and its vertical padding high.
    assert_eq!(first.size.height, px(15. + 2.));
    cx.press(&second);
    assert_eq!(presses.get(), 1);
}

#[test]
fn the_status_line_of_a_card_sidebar_is_the_foot_height_and_shows_a_notice_with_its_controls() {
    // The status line is the generated sidebarStatus: a status of the sidebar `<card>:<side>` labelled by its text, foot-h high under
    // its top line, holding the generated cardStatusText or, in place of it, the sidebar notice.
    let frame = frame_look();
    let presses = Rc::new(Cell::new(0));
    let (action, close) = (counted(&presses), counted(&presses));
    let (binder, mut cx) = draw(move |binder| {
        div()
            .w(px(240.))
            .child(
                SidebarStatus::new(
                    binder,
                    "core.card.sidebar.status",
                    "파일",
                    "c1:left",
                    frame.palette.bw,
                    frame,
                )
                .part(CardStatusText::new("파일", frame.palette.muted, frame)),
            )
            .child(
                SidebarStatus::new(
                    binder,
                    "core.card.sidebar.status",
                    "플러그인 없음",
                    "c1:right",
                    frame.palette.bw,
                    frame,
                )
                .part(
                    NoticeCardLine::new(
                        binder,
                        "core.card.notice",
                        "c1:right",
                        "플러그인 없음 · files",
                        "error",
                        frame,
                    )
                    .part(
                        NoticeCardAction::new(binder, "core.notices.action", "설치", "n1", frame)
                            .on_press(action.clone()),
                    )
                    .part(
                        NoticeCardClose::new(binder, "core.notices.close", "×", frame)
                            .on_press(close.clone()),
                    ),
                ),
            )
            .into_any_element()
    });
    let status = find(&binder, "core.card.sidebar.status", 0);
    assert_eq!(status.role, Some("status"));
    assert_eq!(status.facts.text.as_deref(), Some("파일"));
    assert_eq!(
        rect(&status),
        Bounds::new(point(px(0.), px(0.)), size(px(240.), px(22.)))
    );
    assert_eq!(
        rect(&find(&binder, "core.card.sidebar.status", 1)).origin.y,
        px(22.)
    );
    // The notice line is the generated card line, the element core.card.notice keyed by its sidebar and a status on every host; the
    // error toast is the alert (docs/spec/notifications.md#sidebar-notice).
    let line = find(&binder, "core.card.notice", 0);
    assert_eq!(
        (line.item.as_ref(), line.role),
        ("c1:right", Some("status"))
    );
    assert_eq!(
        find(&binder, "core.card.sidebar.status", 1).role,
        Some("status")
    );
    for (name, text) in [("core.notices.action", "설치"), ("core.notices.close", "×")] {
        let element = find(&binder, name, 0);
        assert_eq!(element.role, Some("button"), "{name}");
        assert_eq!(
            (element.facts.text.as_deref(), element.facts.disabled),
            (Some(text), Some(false)),
            "{name}"
        );
        cx.press(&element);
    }
    assert_eq!(presses.get(), 2);
}

#[test]
fn the_edge_button_of_a_hidden_side_fills_its_place() {
    let look = look();
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let place = Bounds::new(point(px(2.), px(30.)), size(px(22.), px(140.)));
    let (binder, mut cx) = draw(move |binder| {
        div()
            .size(px(400.))
            .child(sidebar_edge_button(
                binder,
                place,
                "왼쪽",
                true,
                &look,
                press.clone(),
                div(),
            ))
            .into_any_element()
    });
    let edge = find(&binder, "core.sidebar.edge", 0);
    assert_eq!(edge.role, Some("button"));
    assert_eq!(rect(&edge), place);
    assert_eq!(
        (edge.facts.text.as_deref(), edge.facts.disabled),
        (Some("왼쪽"), Some(false))
    );
    cx.press(&edge);
    assert_eq!(presses.get(), 1);
}

/// The texts of a sidebar take the declared font of each part, a font id of `workbench.json` whose stack gives the family and the
/// fallbacks over the families of the text system: the number, the name and the layout word of a head
/// and the name of a section (mono-system, the generated SidebarHeadOrder, SidebarHeadTitle, SidebarHeadLayout and SidebarSectionName) and
/// the chips of a tabs set (mono-system).
#[test]
fn each_text_of_a_sidebar_takes_the_stack_of_its_declared_font() {
    let (app, fonts) = fonts::app(&["Menlo", "SFMono-Regular"]);
    draw_in(app, move |binder| {
        div()
            .w(px(300.))
            .child(SidebarHeadOrder::new("1", frame_look()))
            .child(SidebarHeadTitle::new("Left", frame_look()))
            .child(SidebarHeadLayout::new("2x1", frame_look()))
            .child(SidebarSectionName::new(
                binder,
                "core.sidebar.section.name",
                "Files",
                "left/files",
                frame_look(),
            ))
            .child(SidebarTab::new(
                binder,
                "core.sidebar.section.tab",
                "Tree",
                "left/tree",
                false,
                false,
                frame_look(),
            ))
            .child(SidebarTab::new(
                binder,
                "core.sidebar.section.tab",
                "gone",
                "left/gone",
                false,
                true,
                frame_look(),
            ))
            .into_any_element()
    });
    let declared = declarations();
    let stack = |id: &str| fonts.chosen(&FontStack::declared(declared.font_stack(id)));
    for (text, font) in [
        ("1", stack("mono-system")),
        ("Left", stack("mono-system")),
        ("2x1", stack("mono-system")),
        ("Files", stack("mono-system")),
        ("Tree", stack("mono-system")),
        ("gone", stack("mono-system")),
    ] {
        assert_eq!(fonts.line(text), font, "{text}");
    }
}

/// The heights of the sections of a vertical list set are one model in every host: gpuikit runs the shared cases of
/// docs/spec/cases/layout/section-heights.json, as the page and mygo run them (docs/spec/plugins.md#sections).
#[test]
fn the_section_heights_follow_the_shared_cases() {
    use soksak_workbench_gpuikit::{
        components_sidebar::section_heights,
        plugins::{Section, SectionHeight},
        sidebar_sections::DrawnSection,
    };
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/layout/section-heights.json"
    ))
    .unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut look = look();
        look.section_min_h = case["least"].as_f64().unwrap() as f32;
        look.section_cap_h = case["caption"].as_f64().unwrap() as f32;
        let sections: Vec<DrawnSection> = case["sections"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(at, section)| DrawnSection {
                section: Section {
                    id: format!("probe.s{at}"),
                    name: format!("s{at}"),
                    composition: serde_json::Value::Null,
                    height: match section["height"].as_u64() {
                        Some(points) => SectionHeight::Points(points as u32),
                        None => SectionHeight::Fill,
                    },
                    caption: section["caption"].as_bool().unwrap(),
                },
                plugin: "probe".into(),
                surface_id: format!("s{at}"),
            })
            .collect();
        let heights = section_heights(&sections, &look, case["room"].as_f64().unwrap() as f32);
        let want: Vec<f32> = case["heights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|height| height.as_f64().unwrap() as f32)
            .collect();
        assert_eq!(heights.len(), want.len(), "{name}");
        for (at, (height, want)) in heights.iter().zip(&want).enumerate() {
            assert!(
                (height - want).abs() < 1e-3,
                "{name}: section {at} is {height}, not {want}"
            );
        }
    }
}

// window is the window sidebar of the card helper: the generated SidebarWindow draws the head with the hover of the window (F1987-35.30).
fn window(binder: &Rc<Binder>, press: Press) -> gpui_kit::AnyElement {
    let inner = binder.clone();
    SidebarWindow::new(
        binder,
        "core.card",
        "left",
        "왼쪽 창 사이드바",
        px(0.),
        px(0.),
        px(200.),
        px(300.),
        false,
        frame_look(),
    )
    .head(move |hovered| {
            let fold = if hovered {
                SidebarFoldHold::new("left", true, frame_look())
                    .part(
                        SidebarFold::new(
                            &inner,
                            "core.sidebar.fold",
                            "왼쪽 창 사이드바 숨기기",
                            "card-close",
                            "left",
                            frame_look(),
                        )
                        .on_press(press),
                    )
                    .into_any_element()
            } else {
                Bound::absent(inner.clone(), "core.sidebar.fold")
                    .item("left")
                    .role("button")
                    .on_press(press)
                    .into_any_element()
            };
            SidebarHead::new(
                &inner,
                "core.sidebar.head",
                "왼쪽 창 사이드바",
                "left",
                frame_look(),
            )
            .children([StatusSpacer.into_any_element(), fold])
            .into_any_element()
    })
    .into_any_element()
}

#[test]
fn the_fold_of_a_window_sidebar_shows_under_its_hover_and_draws_again_without_a_panic() {
    let presses = Rc::new(Cell::new(0));
    let press = counted(&presses);
    let (binder, mut cx) = draw(move |binder| window(binder, press.clone()));
    let hidden = find(&binder, "core.sidebar.fold", 0);
    assert_eq!(
        hidden.bounds, None,
        "the fold shows without the pointer over the window sidebar"
    );
    // The pointer over the window sidebar shows the fold in the next frame, and the frames after it draw it again (F1987-35.30).
    cx.hover(point(px(100.), px(150.)));
    cx.hover(point(px(101.), px(150.)));
    let fold = find(&binder, "core.sidebar.fold", 0);
    assert!(
        fold.bounds.is_some_and(|bounds| bounds.size.width > px(0.)),
        "the fold does not show under the pointer: {:?}",
        fold.bounds
    );
    cx.press(&fold);
    assert_eq!(presses.get(), 1);
}
