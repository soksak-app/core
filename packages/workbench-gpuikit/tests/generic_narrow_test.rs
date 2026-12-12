//! The generic kinds at a narrow width in a window of the GPUI test platform (docs/spec/spec-renderer.md#generic-kinds, F2150), as the
//! page and mygo draw them.

#[path = "support/fonts.rs"]
mod fonts;

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use serde_json::{Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::{
    binder::Binder,
    components::{FrameLook, Palette, read_font_families},
    components_binder::Root,
    components_spec::{SpecDispatcher, SpecPress},
    components_spec_kinds::generated_spec_kinds,
    spec_surface::SpecSurface,
};

/// The hint of the room composer, which needs more than 2 rows at the width of its field.
const HINT: &str = "메시지… (Enter 전송, @이름 지목, @all 모두)";
/// The width of the field: the room column of 168 points less the send button and the gap of the row.
const WIDTH: f32 = 100.;
/// The conversation column of the room in the default arrangement of two cards.
const COLUMN: f32 = 168.;

fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    }
}

/// SpecPage draws a spec surface through the generated drawers, in a column of its width.
struct SpecPage {
    binder: Rc<Binder>,
    surface: SpecSurface,
    dispatcher: SpecDispatcher,
    width: f32,
}

impl Render for SpecPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self.surface.tree();
        let drawn = self.dispatcher.draw("tab-1", &tree, window, cx);
        Root::new(self.binder.clone())
            .child(div().w(px(self.width)).flex().flex_col().children(drawn))
    }
}

/// bounds draws spec with the draft draft of its element room.input in a column width wide and returns the bounds of the element name.
fn bounds(app: &mut TestAppContext, spec: Value, draft: &str, width: f32, name: &str) -> Bounds<Pixels> {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let mut surface = SpecSurface::new("probe", "tab-1", &spec.to_string(), DEFAULT_UI_CAPS).unwrap();
    surface.offer(
        "ui.state",
        json!({"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}),
        Box::new(|_| {}),
    );
    surface.frame();
    surface.set_draft("room.input", "", draft);
    let press = SpecPress::new(|_, _, _, _, _, _| {});
    let dispatcher = SpecDispatcher::new(
        "gpuikit",
        Rc::new(|_| {}),
        vec![generated_spec_kinds(binder.clone(), look(), press)],
    );
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view({
        let binder = binder.clone();
        move |_, _| SpecPage { binder, surface, dispatcher, width }
    });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    binder
        .tree()
        .into_iter()
        .find(|element| element.name == name)
        .unwrap_or_else(|| panic!("the element {name} is drawn"))
        .bounds
        .expect("the element has bounds")
}

/// height draws the TextArea of 2 to 8 rows with the hint HINT and the draft draft and returns the height of the element room.input.
fn height(app: &mut TestAppContext, draft: &str) -> Pixels {
    let spec = json!({"kind": "TextArea", "expose": "room.input", "props": {"hint": HINT, "rows": 2, "maxRows": 8}});
    bounds(app, spec, draft, WIDTH, "room.input").size.height
}

#[gpui_kit::test]
fn a_generic_text_without_expose_draws_without_an_element_name(app: &mut TestAppContext) {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    struct UnnamedText {
        binder: Rc<Binder>,
    }
    impl Render for UnnamedText {
        fn render(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            Root::new(self.binder.clone()).part(
                soksak_workbench_gpuikit::components_generic::GenericText::new(
                    "room", false, false, "default", "default", "regular", look(),
                ).named(&self.binder, ""),
            )
        }
    }
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view({
        let binder = binder.clone();
        move |_, _| UnnamedText { binder }
    });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx) });
    }
    assert!(binder.tree().iter().all(|element| !element.name.is_empty()), "the unnamed text was recorded as an exposed element");
    assert!(soksak_workbench_gpuikit::components::take_draw_errors().is_empty(), "an empty expose must not be reported as undeclared");
}

/// A TextArea of rows whose draft is empty is as high as its whole hint wrapped at its width, as a draft of that text makes it
/// (F2150.1).
#[gpui_kit::test]
fn a_generic_text_area_holds_its_whole_hint_at_a_narrow_width(app: &mut TestAppContext) {
    let short = height(app, "x");
    let typed = height(app, HINT);
    assert!(
        typed > short,
        "a draft of the hint is {typed:?} high, no higher than a draft of one line ({short:?}): the field does not wrap"
    );
    assert_eq!(
        height(app, ""),
        typed,
        "the empty field is as high as its hint as a draft"
    );
}

/// A Row of wrap breaks its children into lines and a Select of shrink gives way to the room of its line, so the head of the room keeps
/// its stop button whole and inside the conversation column of 168 points (F2150.2).
#[gpui_kit::test]
fn a_generic_row_of_wrap_keeps_its_button_whole_at_a_narrow_width(app: &mut TestAppContext) {
    let head = |wrap: bool| {
        json!({"kind": "Row", "props": {"wrap": wrap}, "children": [
            {"kind": "Select", "expose": "room.group", "props": {"options": [{"value": "g", "label": "processing-agents-of-the-room"}], "now": "g", "shrink": wrap}},
            {"kind": "Badge", "props": {"text": "4명 작업 · 12분", "tone": "acc"}},
            {"kind": "Button", "expose": "room.stop", "props": {"label": "대화 멈추기"}}]})
    };
    let whole = bounds(app, head(false), "", 1000., "room.stop");
    let narrow = bounds(app, head(true), "", COLUMN, "room.stop");
    assert!(
        narrow.right() <= px(COLUMN) + px(0.5),
        "the stop button ends at {:?}, past the column of {COLUMN}",
        narrow.right()
    );
    assert!(
        narrow.size.width >= whole.size.width - px(0.5),
        "the stop button is {:?} wide, cut from its {:?}",
        narrow.size.width,
        whole.size.width
    );
}
