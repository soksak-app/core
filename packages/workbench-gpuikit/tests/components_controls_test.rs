//! The controls of the component set in a window of the GPUI test platform: each records its element with its element name, its
//! role, the bounds of the measures of the design sheet and the handler that its press runs ([controls](../../../docs/spec/settings.md#controls),
//! `docs/spec/cases/form-components-sheet.json`).

#[path = "support/fonts.rs"]
mod fonts;

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, TestAppContext, VisualTestContext, Window,
    base::{input::InputState, test_support},
    div, px,
};
use serde_json::Value;
use soksak_workbench_gpuikit::{
    binder::{Binder, Element, Press},
    components::{FrameLook, Look, Palette, mono_font, read_font_families},
    components_binder::Root,
    components_cards::CardButton,
    components_controls::{
        Badge, Button, Caption, Chip, ChipRemove, Choice, ControlsButton, ControlsSegmented,
        ControlsSelect, ControlsToggle, Number, Search, SelectOption, Slider, Text, Tone, Variant,
        choosing,
    },
    declarations::declarations,
};

/// The measure name of the component component of the design sheet.
fn sheet(component: &str, name: &str) -> f32 {
    let path = format!(
        "{}/../../docs/spec/cases/form-components-sheet.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let root: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let measures = root["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == component)
        .unwrap_or_else(|| panic!("the sheet has no component {component}"))["measures"]
        .as_array()
        .unwrap()
        .clone();
    measures
        .iter()
        .find(|measure| measure["name"] == name)
        .unwrap_or_else(|| panic!("the sheet has no measure {name} of {component}"))["value"]
        .as_f64()
        .unwrap() as f32
}

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

/// Draw gives the controls of a page.
type Draw = dyn Fn(&Rc<Binder>) -> Vec<AnyElement>;

/// DrawFields gives the field controls of a page over its input states.
type DrawFields = dyn Fn(&Rc<Binder>, &[Entity<InputState>]) -> Vec<AnyElement>;

/// Page draws the controls that its draw function gives, in a column under the root of the window.
struct Page {
    binder: Rc<Binder>,
    draw: Box<Draw>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .children((self.draw)(&self.binder)),
        )
    }
}

/// draw opens a window that draws the controls of draw, draws a frame and returns the binder and the window.
fn draw(
    app: &mut TestAppContext,
    draw: impl Fn(&Rc<Binder>) -> Vec<AnyElement> + 'static,
) -> (Rc<Binder>, &mut VisualTestContext) {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let (_, cx) = app.add_window_view({
        let binder = binder.clone();
        move |_, _| Page {
            binder,
            draw: Box::new(draw),
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (binder, cx)
}

fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// facts returns the text and the disabled state that the component of element states.
fn facts(element: &Element) -> (Option<String>, Option<bool>) {
    (element.facts.text.clone(), element.facts.disabled)
}

fn size_of(element: &Element) -> (Pixels, Pixels) {
    let bounds = element.bounds.expect("the element has bounds");
    (bounds.size.width, bounds.size.height)
}

/// press runs the press handler of element in the window cx, as an element request does.
fn press(cx: &mut VisualTestContext, element: &Element) {
    let press = element
        .press
        .clone()
        .expect("the element has a press handler");
    cx.update(|window, cx| press(window, cx));
}

fn log() -> (Rc<RefCell<Vec<String>>>, impl Fn(&str) -> Press) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let make = {
        let seen = seen.clone();
        move |text: &str| -> Press {
            let seen = seen.clone();
            let text = text.to_string();
            Rc::new(move |_, _| seen.borrow_mut().push(text.clone()))
        }
    };
    (seen, make)
}

#[gpui_kit::test]
fn a_button_has_the_measures_of_its_size_and_runs_its_press(app: &mut TestAppContext) {
    let (seen, make) = log();
    let presses = [make("md"), make("sm"), make("icon"), make("disabled")];
    let (binder, cx) = draw(app, move |binder| {
        vec![
            Button::new(binder, "core.settings-tab.button", "확인", look())
                .on_press(presses[0].clone())
                .into_any_element(),
            Button::new(binder, "core.settings-tab.button", "작게", look())
                .small()
                .on_press(presses[1].clone())
                .into_any_element(),
            ControlsButton::new(
                binder,
                "core.settings-tab.button",
                "찾기",
                "",
                "",
                Some("search".into()),
                true,
                false,
                false,
                "secondary",
                "sm",
                look().unframed(),
            )
            .on_press(presses[2].clone())
            .into_any_element(),
            Button::new(binder, "core.settings-tab.button", "꺼짐", look())
                .disabled(true)
                .on_press(presses[3].clone())
                .into_any_element(),
        ]
    });
    let buttons = named(&binder, "core.settings-tab.button");
    assert_eq!(buttons.len(), 4);
    assert!(buttons.iter().all(|button| button.role == Some("button")));
    assert_eq!(size_of(&buttons[0]).1, px(sheet("Button", "height")));
    assert_eq!(size_of(&buttons[1]).1, px(sheet("Button", "height.sm")));
    assert_eq!(
        size_of(&buttons[2]),
        (
            px(sheet("Button", "icon-width.sm")),
            px(sheet("Button", "height.sm"))
        )
    );
    press(cx, &buttons[0]);
    press(cx, &buttons[2]);
    assert_eq!(*seen.borrow(), ["md", "icon"]);
    assert!(
        buttons[3].press.is_none(),
        "a disabled button takes no press"
    );
    assert_eq!(facts(&buttons[0]), (Some("확인".into()), Some(false)));
    assert_eq!(
        facts(&buttons[2]),
        (Some(String::new()), Some(false)),
        "an icon button draws no text"
    );
    assert_eq!(facts(&buttons[3]), (Some("꺼짐".into()), Some(true)));
}

/// The workbench button, `CardButton` of the spec, has the measures of `.ui-button` of the page: its label at the control text size in
/// a line of `line-height`, inside the padding `field-pad-y` and `u-6` and the border of the theme, so a key of buttons of one name
/// runs its press, and a disabled one takes none.
#[gpui_kit::test]
fn a_workbench_button_has_the_measures_of_the_page_button(app: &mut TestAppContext) {
    let (seen, make) = log();
    let presses = [make("add"), make("held")];
    let (binder, cx) = draw(app, move |binder| {
        vec![
            CardButton::new(
                binder,
                "core.card.empty-add",
                "탭 추가",
                "a",
                "",
                "",
                false,
                false,
                false,
                look().unframed(),
            )
            .on_press(presses[0].clone())
            .into_any_element(),
            CardButton::new(
                binder,
                "core.card.empty-add",
                "탭 추가",
                "b",
                "held",
                "",
                true,
                false,
                false,
                look().unframed(),
            )
            .on_press(presses[1].clone())
            .into_any_element(),
        ]
    });
    let buttons = named(&binder, "core.card.empty-add");
    assert_eq!(buttons.len(), 2);
    assert!(buttons.iter().all(|button| button.role == Some("button")));
    let d = declarations();
    let text = look().text("text-control-at-base");
    let line = (f32::from(text) * d.number("line-height") + 1e-3).floor();
    let frame = f32::from(look().palette.bw);
    let height = 2. * (f32::from(d.length("field-pad-y")) + frame) + line;
    // The glyphs of the label, shaped at the control text size: the observed text bounds of the button are the bounds of the
    // whole button, padding included, so they are no measure of the glyphs.
    let glyphs = cx.update(|window, _| {
        let style = window.text_style();
        let text = "탭 추가";
        let run = gpui_kit::TextRun {
            len: text.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
            letter_spacing: gpui_kit::px(0.),
        };
        let size = look().text("text-control-at-base");
        window
            .text_system()
            .shape_line(text.into(), size, &[run], None)
            .width
    });
    let width = f32::from(glyphs) + 2. * (f32::from(d.length("u-6")) + frame);
    for button in &buttons {
        let (w, h) = size_of(button);
        assert!(
            (f32::from(h) - height).abs() < 0.01 && (f32::from(w) - width).abs() < 1.,
            "the workbench button is {w:?} by {h:?}, want {width} by {height}"
        );
    }
    press(cx, &buttons[0]);
    assert_eq!(*seen.borrow(), ["add"]);
    assert!(
        buttons[1].press.is_none(),
        "a disabled button takes no press"
    );
    assert_eq!(facts(&buttons[0]), (Some("탭 추가".into()), Some(false)));
    assert_eq!(facts(&buttons[1]), (Some("탭 추가".into()), Some(true)));
}

/// The button is ControlsButton of the spec, which reads its measures from the declared metrics: those are the measures of the sheet.
#[test]
fn the_look_of_a_button_has_the_measures_of_the_sheet() {
    let d = declarations();
    let length = |name: &str| f32::from(d.length(name));
    assert_eq!(
        (length("field-h"), length("set-btn-pad"), length("set-text")),
        (
            sheet("Button", "height"),
            sheet("Button", "padding-x"),
            sheet("Button", "font-size")
        )
    );
    assert_eq!(
        (
            length("button-sm-h"),
            length("set-btn-sm-pad"),
            length("set-text-sm")
        ),
        (
            sheet("Button", "height.sm"),
            sheet("Button", "padding-x.sm"),
            sheet("Button", "font-size.sm")
        )
    );
    assert_eq!(d.number("set-r"), sheet("Button", "radius"));
    assert_eq!(
        d.number("set-disabled-opacity"),
        sheet("Button", "disabled-opacity")
    );
}

#[gpui_kit::test]
fn a_toggle_is_a_switch_whose_press_runs_the_other_state(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (binder, cx) = draw(app, {
        let seen = seen.clone();
        move |binder| {
            let change = {
                let seen = seen.clone();
                Rc::new(move |value: bool, _: &mut Window, _: &mut App| {
                    seen.borrow_mut().push(value)
                })
            };
            vec![
                ControlsToggle::new(
                    binder,
                    "core.settings-tab.set",
                    "켜기",
                    false,
                    look().unframed(),
                )
                .on_change(change.clone())
                .into_any_element(),
                ControlsToggle::new(
                    binder,
                    "core.settings-tab.set",
                    "끄기",
                    true,
                    look().unframed(),
                )
                .on_change(change.clone())
                .into_any_element(),
                ControlsToggle::new(
                    binder,
                    "core.settings-tab.set",
                    "막힘",
                    true,
                    look().unframed(),
                )
                .disabled(true)
                .on_change(change)
                .into_any_element(),
            ]
        }
    });
    let toggles = named(&binder, "core.settings-tab.set");
    assert_eq!(toggles.len(), 3);
    assert!(toggles.iter().all(|toggle| toggle.role == Some("switch")));
    assert_eq!(
        size_of(&toggles[0]),
        (px(sheet("Toggle", "width")), px(sheet("Toggle", "height")))
    );
    press(cx, &toggles[0]);
    press(cx, &toggles[1]);
    assert_eq!(*seen.borrow(), [true, false]);
    assert!(
        toggles[2].press.is_none(),
        "a disabled switch takes no press"
    );
    assert_eq!(facts(&toggles[0]), (Some(String::new()), Some(false)));
    assert_eq!(facts(&toggles[2]), (Some(String::new()), Some(true)));
    let d = declarations();
    assert_eq!(d.number("set-knob"), sheet("Toggle", "knob-size"));
    assert_eq!(d.number("set-knob-inset"), sheet("Toggle", "knob-inset"));
    assert_eq!(
        d.number("set-toggle-w") - d.number("set-knob") - 2. * d.number("set-knob-inset"),
        sheet("Toggle", "knob-travel")
    );
    assert_eq!(d.number("set-r-pill"), sheet("Toggle", "radius"));
}

#[gpui_kit::test]
fn a_segmented_is_a_radio_group_whose_segments_run_their_value(app: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (binder, cx) = draw(app, {
        let seen = seen.clone();
        move |binder| {
            let choose = {
                let seen = seen.clone();
                Rc::new(
                    move |value: gpui_kit::SharedString, _: &mut Window, _: &mut App| {
                        seen.borrow_mut().push(value.to_string())
                    },
                )
            };
            let choices = vec![
                Choice {
                    value: "dark".into(),
                    text: "어둡게".into(),
                    icon: Some("settings-moon".into()),
                    count: None,
                    disabled: false,
                },
                Choice {
                    value: "light".into(),
                    text: "밝게".into(),
                    icon: None,
                    count: None,
                    disabled: false,
                },
            ];
            vec![
                ControlsSegmented::new(
                    binder,
                    "core.settings-tab.segmented",
                    "core.settings-tab.choice",
                    choices,
                    look().unframed(),
                )
                .now("dark")
                .label("모드")
                .on_choose(choosing(choose))
                .into_any_element(),
            ]
        }
    });
    let boxes = named(&binder, "core.settings-tab.segmented");
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].role, Some("radiogroup"));
    assert_eq!(size_of(&boxes[0]).1, px(sheet("Segmented", "height")));
    let segments = named(&binder, "core.settings-tab.choice");
    assert_eq!(segments.len(), 2);
    assert!(segments.iter().all(|segment| segment.role == Some("radio")));
    let pad = px(sheet("Segmented", "padding"));
    let first = segments[0].bounds.unwrap();
    let second = segments[1].bounds.unwrap();
    assert_eq!(
        second.origin.x - (first.origin.x + first.size.width),
        px(sheet("Segmented", "gap"))
    );
    assert_eq!(
        first.origin.x - boxes[0].bounds.unwrap().origin.x,
        pad + px(sheet("Segmented", "border-width"))
    );
    press(cx, &segments[1]);
    assert_eq!(*seen.borrow(), ["light"]);
    let d = declarations();
    assert_eq!(
        d.number("set-seg-b-pad"),
        sheet("Segmented", "option-padding-x")
    );
    assert_eq!(d.number("set-r-in"), sheet("Segmented", "option-radius"));
    assert_eq!(
        d.number("set-text-sm"),
        sheet("Segmented", "option-font-size")
    );
    assert_eq!(
        d.number("set-input-disabled-opacity"),
        sheet("Segmented", "disabled-opacity")
    );
}

#[gpui_kit::test]
fn a_badge_and_a_chip_have_the_heights_of_the_sheet(app: &mut TestAppContext) {
    let (seen, make) = log();
    let remove = make("remove");
    let (binder, cx) = draw(app, move |binder| {
        vec![
            Badge::new("설치됨", Tone::Ok, look())
                .named(binder, "core.settings-tab.badge")
                .into_any_element(),
            Badge::new("이름 없음", Tone::Warn, look()).into_any_element(),
            Chip::new(binder, "core.settings-tab.value-chip", "agent", look())
                .badge(Badge::new("2", Tone::Acc, look()))
                .remove(ChipRemove {
                    name: "core.settings-tab.row-act".into(),
                    label: "agent 빼기".into(),
                    press: remove.clone(),
                })
                .into_any_element(),
            Chip::new(binder, "core.settings-tab.value-chip", "git", look())
                .missing("플러그인이 없다")
                .into_any_element(),
        ]
    });
    let badges = named(&binder, "core.settings-tab.badge");
    assert_eq!(badges.len(), 1, "a badge without a name is no element");
    assert_eq!(size_of(&badges[0]).1, px(sheet("Badge", "height")));
    let chips = named(&binder, "core.settings-tab.value-chip");
    assert_eq!(chips.len(), 2);
    assert_eq!(size_of(&chips[0]).1, px(sheet("Chip", "height")));
    let removes = named(&binder, "core.settings-tab.row-act");
    assert_eq!(removes.len(), 1);
    assert_eq!(removes[0].role, Some("button"));
    let side = px(sheet("Chip", "remove-button"));
    assert_eq!(size_of(&removes[0]), (side, side));
    let chip = chips[0].bounds.unwrap();
    let x = removes[0].bounds.unwrap();
    assert_eq!(
        chip.right() - x.right(),
        px(sheet("Chip", "padding-right.removable")) + px(sheet("Chip", "border-width"))
    );
    press(cx, &removes[0]);
    assert_eq!(*seen.borrow(), ["remove"]);
    let d = declarations();
    assert_eq!(d.number("set-badge-pad"), sheet("Badge", "padding-x"));
    assert_eq!(d.number("set-text-xs"), sheet("Badge", "font-size"));
    assert_eq!(d.number("set-chip-badge-h"), sheet("Chip", "badge-height"));
    assert_eq!(
        d.number("set-text-chip-badge"),
        sheet("Chip", "badge-font-size")
    );
    assert_eq!(d.number("set-miss-opacity"), sheet("Chip", "miss-opacity"));
    assert_eq!(d.number("set-r-chip"), sheet("Chip", "radius"));
    assert_eq!(d.number("set-chip-gap"), sheet("Chip", "gap"));
}

/// A badge with a tip shows the tip as its tooltip at the pointer after the delay, as the page workbench gives a badge its `title`,
/// such as the badge Development build (docs/spec/settings.md#installed).
#[gpui_kit::test]
fn a_badge_shows_its_tip_as_its_tooltip(app: &mut TestAppContext) {
    let (_, cx) = draw(app, |_| {
        vec![
            Badge::new("개발 빌드", Tone::Warn, look())
                .tip("설치 1.2.0 > 배포 1.1.0")
                .into_any_element(),
        ]
    });
    let frame = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            test_support::begin_frame(window);
            window.refresh();
            window.draw(cx).clear(cx);
            test_support::texts(window)
        })
    };
    let badge = frame(cx)
        .into_iter()
        .find(|snapshot| snapshot.text() == "개발 빌드")
        .expect("the badge draws its text");
    // The pointer stands on whole points, which the device pixels of the tooltip place keep.
    let center = badge.bounds().center();
    let at = gpui_kit::point(
        px(f32::from(center.x).round()),
        px(f32::from(center.y).round()),
    );
    cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    let tips = frame(cx)
        .into_iter()
        .filter(|snapshot| snapshot.text() == "설치 1.2.0 > 배포 1.1.0" && snapshot.visible())
        .count();
    assert_eq!(tips, 1, "the badge shows its tip once under the pointer");
}

/// A Caption, each choice of a Segmented and the text of a Chip record the text that they draw, so a test finds each of them by its
/// text, as it finds the text of the other components.
#[gpui_kit::test]
fn a_caption_a_segment_and_a_chip_record_their_text(app: &mut TestAppContext) {
    let (binder, cx) = draw(app, |binder| {
        let choices = vec![
            Choice {
                value: "dark".into(),
                text: "dark".into(),
                icon: None,
                count: None,
                disabled: false,
            },
            Choice {
                value: "light".into(),
                text: "light".into(),
                icon: None,
                count: None,
                disabled: false,
            },
        ];
        vec![
            Caption::new("a caption", look()).into_any_element(),
            Caption::new("a help caption", look())
                .help()
                .into_any_element(),
            ControlsSegmented::new(
                binder,
                "core.settings-tab.segmented",
                "core.settings-tab.choice",
                choices,
                look().unframed(),
            )
            .now("dark")
            .into_any_element(),
            Chip::new(binder, "core.settings-tab.value-chip", "agent", look()).into_any_element(),
        ]
    });
    let texts = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.draw(cx).clear(cx);
        test_support::texts(window)
    });
    // A segmented control without a change handler does not act.
    let choices = named(&binder, "core.settings-tab.choice");
    assert_eq!(
        choices.iter().map(facts).collect::<Vec<_>>(),
        [
            (Some("dark".into()), Some(true)),
            (Some("light".into()), Some(true))
        ]
    );
    assert_eq!(
        named(&binder, "core.settings-tab.value-chip")[0]
            .facts
            .text
            .as_deref(),
        Some("agent")
    );
    for text in ["a caption", "a help caption", "dark", "light", "agent"] {
        assert!(
            texts
                .iter()
                .any(|snapshot| snapshot.text() == text && snapshot.visible()),
            "no visible text {text:?} among {:?}",
            texts
                .iter()
                .map(|snapshot| snapshot.text())
                .collect::<Vec<_>>()
        );
    }
}

/// FieldPage draws the field controls that its draw function gives over the input states that the page owns.
struct FieldPage {
    binder: Rc<Binder>,
    inputs: Vec<Entity<InputState>>,
    draw: Box<DrawFields>,
}

impl Render for FieldPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .w(px(320.))
                .flex()
                .flex_col()
                .items_start()
                .children((self.draw)(&self.binder, &self.inputs)),
        )
    }
}

/// draw_fields opens a window with count input states that draws the controls of draw, draws a frame and returns the binder, the
/// input states and the window.
fn draw_fields(
    app: &mut TestAppContext,
    count: usize,
    draw: impl Fn(&Rc<Binder>, &[Entity<InputState>]) -> Vec<AnyElement> + 'static,
) -> (Rc<Binder>, Vec<Entity<InputState>>, &mut VisualTestContext) {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let (page, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| FieldPage {
            binder,
            inputs: (0..count)
                .map(|_| cx.new(|cx| InputState::new(window, cx)))
                .collect(),
            draw: Box::new(draw),
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let inputs = cx.update(|_, cx| page.read(cx).inputs.clone());
    (binder, inputs, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// enter runs the value handler of element with text, as an element request does.
fn enter(cx: &mut VisualTestContext, element: &Element, text: &str) {
    let value = element
        .value
        .clone()
        .expect("the element has a value handler");
    cx.update(|window, cx| value(text, window, cx));
}

/// texts returns a change handler that records each text and the record.
/// TextChange is the handler that a control runs with a text.
type TextChange = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

fn texts() -> (Rc<RefCell<Vec<String>>>, TextChange) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let change = {
        let seen = seen.clone();
        Rc::new(move |text: SharedString, _: &mut Window, _: &mut App| {
            seen.borrow_mut().push(text.to_string())
        })
    };
    (seen, change)
}

fn text_of(cx: &mut VisualTestContext, input: &Entity<InputState>) -> String {
    cx.update(|_, cx| input.read(cx).value().to_string())
}

#[gpui_kit::test]
fn a_text_sends_a_typed_text_on_enter_and_a_search_each_change(app: &mut TestAppContext) {
    let (submitted, submit) = texts();
    let (queried, query) = texts();
    let (binder, inputs, cx) = draw_fields(app, 3, move |binder, inputs| {
        vec![
            Text::new(binder, "core.settings-tab.text", &inputs[0], look())
                .key("name")
                .on_submit(submit.clone())
                .into_any_element(),
            Text::new(binder, "core.settings-tab.text", &inputs[1], look())
                .key("off")
                .disabled(true)
                .on_submit(submit.clone())
                .into_any_element(),
            Search::new(binder, "core.settings-tab.find", &inputs[2], look())
                .hint("⌘F")
                .on_query(query.clone())
                .into_any_element(),
        ]
    });
    let fields = named(&binder, "core.settings-tab.text");
    assert_eq!(fields.len(), 2);
    assert!(fields.iter().all(|field| field.role == Some("textbox")));
    assert_eq!(size_of(&fields[0]).1, px(sheet("Text", "height")));
    assert!(fields[1].value.is_none(), "a disabled field takes no value");
    let searches = named(&binder, "core.settings-tab.find");
    assert_eq!(searches[0].role, Some("textbox"));
    // The box of the search draws the field height and holds the field (controlsSearchBox, F1987-7.87).
    let boxes = named(&binder, "core.settings-tab.search-box");
    assert_eq!(boxes[0].role, Some("group"));
    assert_eq!(size_of(&boxes[0]).1, px(sheet("Search", "height")));

    // Typed text goes out on Enter, once; Enter on the same text sends nothing.
    cx.update(|window, cx| inputs[0].update(cx, |input, cx| input.focus(window, cx)));
    cx.simulate_input("agent");
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("enter");
    assert_eq!(*submitted.borrow(), ["agent"]);
    // An element request sets the text and sends it.
    enter(cx, &fields[0], "git");
    assert_eq!(text_of(cx, &inputs[0]), "git");
    assert_eq!(*submitted.borrow(), ["agent", "git"]);

    // Each typed change of a search runs the query, and Escape empties it.
    cx.update(|window, cx| inputs[2].update(cx, |input, cx| input.focus(window, cx)));
    cx.simulate_input("ab");
    redraw(cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(*queried.borrow(), ["a", "ab", ""]);
    let d = declarations();
    assert_eq!(d.number("set-input-pad"), sheet("Text", "padding-x"));
    assert_eq!(d.number("set-text-sm"), sheet("Text", "font-size.mono"));
    // The icon stands the border and u-4 inside the edge of the box, and the text u-3 after the icon, where the design pads the text
    // of its input inside the border; the box lays the hint after the field, so it keeps no end padding for it.
    let (bw, step) = (look().palette.bw, |name: &str| {
        FrameLook {
            palette: look().palette,
            size: look().size,
            frame: 1.,
        }
        .step(name)
    });
    assert_eq!(bw + step("u-4"), px(sheet("Search", "icon-left")));
    assert_eq!(
        step("u-4") + d.length("set-menu-icon") + step("u-3"),
        px(sheet("Search", "padding-left"))
    );
}

#[gpui_kit::test]
fn a_focused_input_blinks_only_while_its_window_is_active(app: &mut TestAppContext) {
    let (_, inputs, cx) = draw_fields(app, 1, |binder, inputs| {
        vec![Text::new(binder, "core.settings-tab.text", &inputs[0], look()).into_any_element()]
    });
    let input = inputs[0].clone();
    cx.update(|window, cx| {
        window.activate_window();
        input.update(cx, |input, cx| input.focus(window, cx));
    });
    cx.run_until_parked();

    let notifications = Rc::new(std::cell::Cell::new(0usize));
    let count = notifications.clone();
    let _observer = cx.update(|_, cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));
    cx.run_until_parked();

    let interval = std::time::Duration::from_millis(500);
    cx.executor().advance_clock(interval);
    cx.run_until_parked();
    assert!(
        notifications.get() > 0,
        "an active focused input must blink"
    );

    cx.deactivate_window();
    cx.update(|window, cx| input.update(cx, |input, cx| input.focus(window, cx)));
    cx.run_until_parked();
    let inactive_notifications = notifications.get();
    cx.executor().advance_clock(interval * 6);
    cx.run_until_parked();
    assert_eq!(
        notifications.get(),
        inactive_notifications,
        "a focused input in an inactive window must not notify while blinking"
    );

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.executor().advance_clock(interval);
    cx.run_until_parked();
    assert!(
        notifications.get() > inactive_notifications,
        "reactivating the focused input's window must restart blinking"
    );
}

/// A Text with a change handler sends each typed change, as the identifier field of the row New account keeps its text in the settings
/// tab ([accounts](../../../docs/spec/plugins.md#accounts)); a disabled one sends none.
#[gpui_kit::test]
fn a_text_with_a_change_handler_sends_each_typed_change(app: &mut TestAppContext) {
    let (changed, change) = texts();
    let (_, inputs, cx) = draw_fields(app, 2, move |binder, inputs| {
        vec![
            Text::new(binder, "core.settings-tab.account-id", &inputs[0], look())
                .key("agent")
                .on_change(change.clone())
                .into_any_element(),
            Text::new(binder, "core.settings-tab.account-id", &inputs[1], look())
                .key("off")
                .disabled(true)
                .on_change(change.clone())
                .into_any_element(),
        ]
    });
    cx.update(|window, cx| inputs[0].update(cx, |input, cx| input.focus(window, cx)));
    cx.simulate_input("wo");
    redraw(cx);
    assert_eq!(*changed.borrow(), ["w", "wo"]);
    cx.update(|window, cx| inputs[1].update(cx, |input, cx| input.focus(window, cx)));
    cx.simulate_input("x");
    redraw(cx);
    assert_eq!(
        *changed.borrow(),
        ["w", "wo"],
        "a disabled field sends no change"
    );
}

#[gpui_kit::test]
fn a_number_steps_inside_its_range_and_sends_an_entry(app: &mut TestAppContext) {
    let (changed, change) = texts();
    let (binder, inputs, cx) = draw_fields(app, 2, move |binder, inputs| {
        vec![
            Number::new(
                binder,
                (
                    "core.settings-tab.stepper",
                    "core.settings-tab.step",
                    "core.settings-tab.number-value",
                ),
                &inputs[0],
                (5, 0, 6),
                look(),
            )
            .key("gap")
            .unit("px")
            .on_change(change.clone())
            .into_any_element(),
            Number::new(
                binder,
                (
                    "core.settings-tab.stepper",
                    "core.settings-tab.step",
                    "core.settings-tab.number-value",
                ),
                &inputs[1],
                (1, 0, 6),
                look(),
            )
            .key("off")
            .disabled(true)
            .on_change(change.clone())
            .into_any_element(),
        ]
    });
    let boxes = named(&binder, "core.settings-tab.stepper");
    assert_eq!(boxes.len(), 2);
    // The box is the group controlsNumber, and its value is the field controlsStepValue (docs/spec/components/controls.json).
    assert!(boxes.iter().all(|stepper| stepper.role == Some("group")));
    let values = named(&binder, "core.settings-tab.number-value");
    assert_eq!(values.len(), 2);
    assert_eq!(size_of(&boxes[0]).1, px(sheet("Number", "height")));
    assert_eq!(text_of(cx, &inputs[0]), "5");
    let steps = named(&binder, "core.settings-tab.step");
    assert_eq!(steps.len(), 4);
    assert!(steps.iter().all(|step| step.role == Some("button")));
    let inner = px(sheet("Number", "height") - 2. * sheet("Number", "border-width"));
    assert_eq!(
        size_of(&steps[0]),
        (px(sheet("Number", "step-width")), inner)
    );
    let stepper = boxes[0].bounds.unwrap();
    assert_eq!(
        steps[0].bounds.unwrap().origin.x - stepper.origin.x,
        px(sheet("Number", "border-width"))
    );
    press(cx, &steps[0]);
    press(cx, &steps[1]);
    assert_eq!(*changed.borrow(), ["4", "6"]);
    assert!(
        steps[2].press.is_none() && steps[3].press.is_none(),
        "the steps of a disabled stepper take no press"
    );
    assert_eq!(
        steps.iter().map(facts).collect::<Vec<_>>(),
        [
            (Some("−".into()), Some(false)),
            (Some("+".into()), Some(false)),
            (Some("−".into()), Some(true)),
            (Some("+".into()), Some(true))
        ]
    );
    assert_eq!(
        (values[0].facts.disabled, values[1].facts.disabled),
        (Some(false), Some(true))
    );
    assert!(values[1].value.is_none());
    enter(cx, &values[0], "40");
    assert_eq!(
        *changed.borrow(),
        ["4", "6", "40"],
        "the store judges the range of an entry"
    );
    let d = declarations();
    assert_eq!(size_of(&values[0]).0, px(sheet("Number", "num-width")));
    assert_eq!(d.number("set-step-text"), sheet("Number", "step-font-size"));
    assert_eq!(
        d.number("set-unit-in-pad-start"),
        sheet("Number", "unit-padding-left")
    );
    assert_eq!(d.number("u-4"), sheet("Number", "unit-padding-right"));
    assert_eq!(
        look().unframed().opacity("alpha-7"),
        sheet("Number", "step-disabled-opacity")
    );
}

#[gpui_kit::test]
fn a_number_at_its_bound_has_no_step_past_it(app: &mut TestAppContext) {
    let (changed, change) = texts();
    let (binder, _, cx) = draw_fields(app, 1, move |binder, inputs| {
        vec![
            Number::new(
                binder,
                (
                    "core.settings-tab.stepper",
                    "core.settings-tab.step",
                    "core.settings-tab.number-value",
                ),
                &inputs[0],
                (6, 0, 6),
                look(),
            )
            .step(2)
            .on_change(change.clone())
            .into_any_element(),
        ]
    });
    let steps = named(&binder, "core.settings-tab.step");
    assert!(
        steps[1].press.is_none(),
        "the step past the maximum takes no press"
    );
    press(cx, &steps[0]);
    assert_eq!(*changed.borrow(), ["4"]);
}

#[gpui_kit::test]
fn a_slider_has_the_track_and_the_value_box_of_the_sheet(app: &mut TestAppContext) {
    let (changed, change) = texts();
    let (binder, inputs, cx) = draw_fields(app, 2, move |binder, inputs| {
        vec![
            Slider::new(
                binder,
                "core.settings-tab.set",
                (
                    "core.settings-tab.number-box",
                    "core.settings-tab.number-value",
                ),
                &inputs[0],
                (120, 80, 400, 1),
                "pt",
                look(),
            )
            .key("sidebarMinWidth")
            .on_change(change.clone())
            .into_any_element(),
            Slider::new(
                binder,
                "core.settings-tab.set",
                (
                    "core.settings-tab.number-box",
                    "core.settings-tab.number-value",
                ),
                &inputs[1],
                (4, 0, 32, 1),
                "px",
                look(),
            )
            .key("gap")
            .disabled(true)
            .on_change(change.clone())
            .into_any_element(),
        ]
    });
    let ranges = named(&binder, "core.settings-tab.set");
    assert_eq!(ranges.len(), 2);
    assert!(ranges.iter().all(|range| range.role == Some("slider")));
    let range = ranges[0].bounds.unwrap();
    assert_eq!(range.size.height, px(sheet("Slider", "track-height")));
    let values = named(&binder, "core.settings-tab.number-value");
    assert!(values.iter().all(|value| value.role == Some("spinbutton")));
    // The value stands in its box, controlsSliderValueBox, which has the size of the .c-num-w of the design.
    let boxes = named(&binder, "core.settings-tab.number-box");
    assert!(boxes.iter().all(|each| each.role == Some("group")));
    let value = boxes[0].bounds.unwrap();
    assert!(values[0].bounds.unwrap().right() <= value.right());
    assert_eq!(
        (value.size.width, value.size.height),
        (
            px(sheet("Slider", "value-box-width")),
            px(sheet("Slider", "value-box-height"))
        )
    );
    assert_eq!(value.origin.x - range.right(), px(sheet("Slider", "gap")));
    assert_eq!(
        value.right() - range.origin.x,
        px(320.),
        "the slider fills its row"
    );
    assert_eq!(text_of(cx, &inputs[0]), "120");
    enter(cx, &ranges[0], "200");
    enter(cx, &values[0], "300");
    assert_eq!(*changed.borrow(), ["200", "300"]);
    assert!(ranges[1].value.is_none() && values[1].value.is_none());
    assert_eq!(
        (ranges[0].facts.disabled, values[0].facts.disabled),
        (Some(false), Some(false))
    );
    assert_eq!(
        (ranges[1].facts.disabled, values[1].facts.disabled),
        (Some(true), Some(true))
    );
    let d = declarations();
    assert_eq!(d.number("set-range-r"), sheet("Slider", "track-radius"));
    assert_eq!(
        d.number("set-range-min-w"),
        sheet("Slider", "track-min-width")
    );
    assert_eq!(d.number("set-range-thumb"), sheet("Slider", "thumb-size"));
    assert_eq!(
        d.number("set-range-thumb-ring"),
        sheet("Slider", "thumb-border")
    );
    // The value field starts after u-3 and the unit ends u-4 before the end of the box (controlsSliderValue, controlsStepUnitText).
    let steps = d.scale_steps(13., 10.);
    assert_eq!(steps["u-3"], sheet("Slider", "value-box-padding-left"));
    assert_eq!(steps["u-4"], sheet("Slider", "unit-inset-right"));
    assert_eq!(
        d.number("set-disabled-opacity"),
        sheet("Slider", "disabled-opacity")
    );
}

/// The thumb of a slider stands in a ring of set-range-thumb-ring in bg1, the surface of the tab, as the `.set-range` thumb of the page
/// ([controls](../../../docs/spec/settings.md#controls)).
#[gpui_kit::test]
fn the_thumb_of_a_slider_stands_in_a_ring_of_bg1(app: &mut TestAppContext) {
    let (_, _, cx) = draw_fields(app, 1, move |binder, inputs| {
        vec![
            Slider::new(
                binder,
                "core.settings-tab.set",
                (
                    "core.settings-tab.number-box",
                    "core.settings-tab.number-value",
                ),
                &inputs[0],
                (120, 80, 400, 1),
                "pt",
                look(),
            )
            .into_any_element(),
        ]
    });
    let d = declarations();
    let (thumb, ring) = (
        d.number("set-range-thumb"),
        d.number("set-range-thumb-ring"),
    );
    // GPUI paints a round quad with a line as several quads of the same bounds and line (Window::insert_quad), so the ring is each
    // line color that a quad of the thumb paints.
    let mut rings: Vec<gpui_kit::Hsla> = Vec::new();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        for quad in window.painted_quads() {
            if quad.bounds.size.width.0 == thumb * scale
                && quad.border_widths.top.0 == ring * scale
                && !rings.contains(&quad.border_color)
            {
                rings.push(quad.border_color);
            }
        }
    });
    let bg1: gpui_kit::Hsla = look().palette.bg1.into();
    assert_eq!(rings, [bg1], "the ring of the thumb");
}

/// A Badge takes the color of its tone as `.set-badge[data-tone]` of the page does: ok from ok, acc from rail, warn from warn, err
/// from no and neutral from fg2 ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn a_badge_takes_the_color_of_its_tone() {
    let look = look();
    let p = look.palette;
    let tones = [
        (Tone::Ok, p.ok, "ok"),
        (Tone::Acc, p.rail, "rail"),
        (Tone::Warn, p.warn, "warn"),
        (Tone::Err, p.no, "no"),
        (Tone::Neutral, p.fg2, "fg2"),
    ];
    let found: Vec<String> = tones
        .into_iter()
        .filter(|(tone, color, _)| tone.color(&look) != *color)
        .map(|(tone, _, token)| {
            format!("{tone:?}: {:?}, want the token {token}", tone.color(&look))
        })
        .collect();
    assert!(
        found.is_empty(),
        "{} differences:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[gpui_kit::test]
fn a_select_opens_its_options_and_runs_only_a_choice(app: &mut TestAppContext) {
    let (chosen, choose) = texts();
    let (binder, _, cx) = draw_fields(app, 0, move |binder, _| {
        let options = ["auto", "always", "never"]
            .into_iter()
            .map(|value| SelectOption {
                value: value.into(),
                text: value.to_uppercase().into(),
                hint: (value == "auto").then(|| "기본".into()),
            })
            .collect();
        vec![
            ControlsSelect::new(
                binder,
                "core.settings-tab.choice",
                "core.settings-tab.choice",
                "core.settings-tab.select-value",
                options,
                look().unframed(),
            )
            .item("update")
            .now("always")
            .label("업데이트")
            .on_choose(choosing(choose.clone()))
            .into_any_element(),
        ]
    });
    let boxes = named(&binder, "core.settings-tab.choice");
    assert_eq!(boxes.len(), 1, "a closed select shows no option");
    assert_eq!(boxes[0].role, Some("combobox"));
    assert_eq!(facts(&boxes[0]), (Some("ALWAYS".into()), Some(false)));
    assert_eq!(size_of(&boxes[0]).1, px(sheet("Select", "height")));
    press(cx, &boxes[0]);
    redraw(cx);
    assert!(chosen.borrow().is_empty(), "opening runs nothing");
    let open = named(&binder, "core.settings-tab.choice");
    assert_eq!(open.len(), 4);
    let options = &open[1..];
    assert!(options.iter().all(|option| option.role == Some("option")));
    // An option states no disabled fact, as the option of the page has no disabled state.
    assert_eq!(facts(&options[0]), (Some("AUTO".into()), None));
    let trigger = open[0].bounds.unwrap();
    let first = options[0].bounds.unwrap();
    assert_eq!(first.size.height, declarations().length("field-h"));
    assert!(
        first.origin.y >= trigger.bottom() + declarations().length("set-pop-gap"),
        "the list opens under the box"
    );
    press(cx, &options[2]);
    redraw(cx);
    assert_eq!(*chosen.borrow(), ["never"]);
    assert_eq!(
        named(&binder, "core.settings-tab.choice").len(),
        1,
        "a choice closes the list"
    );
    enter(cx, &boxes[0], "auto");
    assert_eq!(*chosen.borrow(), ["never", "auto"]);
    let d = declarations();
    assert_eq!(d.number("set-input-pad"), sheet("Select", "padding-left"));
    assert_eq!(d.number("u-4"), sheet("Select", "padding-right"));
    assert_eq!(d.number("u-4"), sheet("Select", "gap"));
}

/// select draws the select of a_select_opens_its_options_and_runs_only_a_choice for the pointer and key tests, and returns its
/// binder, its window and the record of its choices.
fn select(
    app: &mut TestAppContext,
) -> (Rc<Binder>, &mut VisualTestContext, Rc<RefCell<Vec<String>>>) {
    let (chosen, choose) = texts();
    let (binder, _, cx) = draw_fields(app, 0, move |binder, _| {
        let options = ["auto", "always", "never"]
            .into_iter()
            .map(|value| SelectOption {
                value: value.into(),
                text: value.to_uppercase().into(),
                hint: None,
            })
            .collect();
        vec![
            ControlsSelect::new(
                binder,
                "core.settings-tab.choice",
                "core.settings-tab.choice",
                "core.settings-tab.select-value",
                options,
                look().unframed(),
            )
            .item("update")
            .now("always")
            .label("업데이트")
            .on_choose(choosing(choose.clone()))
            .into_any_element(),
        ]
    });
    (binder, cx, chosen)
}

/// open clicks the box of the select with the pointer and returns the elements of the open list, the box first.
fn open_by_pointer(binder: &Binder, cx: &mut VisualTestContext) -> Vec<Element> {
    let boxes = named(binder, "core.settings-tab.choice");
    cx.simulate_click(
        boxes[0].bounds.unwrap().center(),
        gpui_kit::Modifiers::none(),
    );
    redraw(cx);
    let open = named(binder, "core.settings-tab.choice");
    assert_eq!(open.len(), 4, "a click on the box opens the list");
    open
}

/// A click of the pointer on an option chooses it, although the option takes no focus, and closes the list
/// (docs/spec/components/controls.json controlsSelect).
#[gpui_kit::test]
fn a_click_on_an_option_chooses_it(app: &mut TestAppContext) {
    let (binder, cx, chosen) = select(app);
    let open = open_by_pointer(&binder, cx);
    cx.simulate_click(
        open[3].bounds.unwrap().center(),
        gpui_kit::Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(*chosen.borrow(), ["never"]);
    assert_eq!(
        named(&binder, "core.settings-tab.choice").len(),
        1,
        "a choice closes the list"
    );
}

/// leave opens the select, moves the focus off its box by leave and asserts that the list closed and nothing was chosen
/// (docs/spec/components/controls.json controlsSelect).
fn leave_closes_the_list(app: &mut TestAppContext, leave: &str) {
    let (binder, cx, chosen) = select(app);
    open_by_pointer(&binder, cx);
    match leave {
        "command" => cx.update(|window, cx| window.blur(cx)),
        keys => cx.simulate_keystrokes(keys),
    }
    redraw(cx);
    assert_eq!(
        named(&binder, "core.settings-tab.choice").len(),
        1,
        "{leave} left the list open"
    );
    assert!(
        chosen.borrow().is_empty(),
        "{leave} chose {:?}",
        chosen.borrow()
    );
}

#[gpui_kit::test]
fn tab_closes_the_open_list(app: &mut TestAppContext) {
    leave_closes_the_list(app, "tab");
}

#[gpui_kit::test]
fn shift_tab_closes_the_open_list(app: &mut TestAppContext) {
    leave_closes_the_list(app, "shift-tab");
}

#[gpui_kit::test]
fn a_focus_command_closes_the_open_list(app: &mut TestAppContext) {
    leave_closes_the_list(app, "command");
}

/// The controls draw the values of code in the UI mono font of the declaration (ui-mono-font), where the settings of the page
/// workbench set it: the text of a mono Text field (`.set-input--mono`), the value of a Number (`.set-num`) and the value box of a
/// Slider (`.set-num-box`), the key hint of a Search (`.set-kbd`) and the hint of a Select option (`.set-opt__hint`), each in the
/// family and the fallbacks that the stack takes over the families of the text system. The text of a plain field and of an option
/// stays in the font of the window.
#[test]
fn the_values_of_code_take_the_ui_mono_font() {
    let (mut app, fonts) = fonts::app(&["D2Coding", "JetBrains Mono", "Menlo"]);
    let (binder, _, cx) = draw_fields(&mut app, 5, |binder, inputs| {
        let option = |value: &str, hint: Option<&str>| SelectOption {
            value: value.to_string().into(),
            text: value.to_uppercase().into(),
            hint: hint.map(|hint| hint.to_string().into()),
        };
        vec![
            Text::new(binder, "core.settings-tab.text", &inputs[0], look())
                .key("path")
                .mono()
                .into_any_element(),
            Text::new(binder, "core.settings-tab.text", &inputs[1], look())
                .key("name")
                .into_any_element(),
            Search::new(binder, "core.settings-tab.find", &inputs[2], look())
                .hint("F3")
                .into_any_element(),
            Number::new(
                binder,
                (
                    "core.settings-tab.stepper",
                    "core.settings-tab.step",
                    "core.settings-tab.number-value",
                ),
                &inputs[3],
                (5, 0, 6),
                look(),
            )
            .key("gap")
            .into_any_element(),
            Slider::new(
                binder,
                "core.settings-tab.set",
                (
                    "core.settings-tab.number-box",
                    "core.settings-tab.number-value",
                ),
                &inputs[4],
                (120, 80, 400, 1),
                "pt",
                look(),
            )
            .key("width")
            .into_any_element(),
            ControlsSelect::new(
                binder,
                "core.settings-tab.choice",
                "core.settings-tab.choice",
                "core.settings-tab.select-value",
                vec![option("auto", Some("default")), option("never", None)],
                look().unframed(),
            )
            .item("update")
            .now("never")
            .into_any_element(),
        ]
    });
    let fields = named(&binder, "core.settings-tab.text");
    enter(cx, &fields[0], "~/code");
    enter(cx, &fields[1], "plain");
    press(cx, &named(&binder, "core.settings-tab.choice")[0]);
    redraw(cx);
    let mono = fonts.chosen(&mono_font());
    let mut findings = Vec::new();
    for text in ["~/code", "F3", "5", "120", "default"] {
        if fonts.line(text) != mono {
            findings.push(format!("{text:?}: {:?}", fonts.line(text)));
        }
    }
    for text in ["plain", "AUTO"] {
        if fonts.line(text) == mono {
            findings.push(format!("{text:?}: the mono font"));
        }
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}
