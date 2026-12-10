//! The generic kinds at a narrow width in a window of the GPUI test platform (docs/spec/spec-renderer.md#generic-kinds, F2150), as the
//! page and mygo draw them.

#[path = "support/fonts.rs"]
mod fonts;

use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use serde_json::json;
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

fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    }
}

/// AreaPage draws the spec surface of one TextArea of 2 to 8 rows with the hint HINT through the generated drawers, in a column of
/// WIDTH.
struct AreaPage {
    binder: Rc<Binder>,
    surface: SpecSurface,
    dispatcher: SpecDispatcher,
}

impl Render for AreaPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self.surface.tree();
        let drawn = self.dispatcher.draw("tab-1", &tree, window, cx);
        Root::new(self.binder.clone()).child(div().w(px(WIDTH)).flex().flex_col().children(drawn))
    }
}

/// height draws the TextArea with the draft draft and returns the height of the element room.input.
fn height(app: &mut TestAppContext, draft: &str) -> Pixels {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let spec = json!({"kind": "TextArea", "expose": "room.input", "props": {"hint": HINT, "rows": 2, "maxRows": 8}});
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
        move |_, _| AreaPage { binder, surface, dispatcher }
    });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    let field = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "room.input")
        .expect("the TextArea is the element room.input");
    field.bounds.expect("the TextArea has bounds").size.height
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
