//! The root of a spec surface in its seat in a window of the GPUI test platform
//! ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view), F2181): the root is the generated component
//! cardSpecSurface, a column that fills the seat, so a Column of fill in the tree takes the height that its siblings leave and the foot
//! band of the clubhouse room stands at the bottom of the seat, as the page and mygo draw it.

#[path = "support/fonts.rs"]
mod fonts;

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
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
    components_spec_place::SpecRects,
    spec_host::spec_root,
    spec_surface::SpecSurface,
};

/// The seat of the room tab: a card body of 752 by 600 points.
const SEAT: (f32, f32) = (752., 600.);

fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    }
}

/// Seat draws a spec surface through spec_root in a seat of SEAT.
struct Seat {
    binder: Rc<Binder>,
    surface: SpecSurface,
    dispatcher: SpecDispatcher,
    rects: SpecRects,
}

impl Render for Seat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self.surface.tree();
        let nodes = self.dispatcher.draw("tab-1", &tree, window, cx);
        Root::new(self.binder.clone()).child(div().w(px(SEAT.0)).h(px(SEAT.1)).child(spec_root(
            nodes,
            tree,
            look(),
            self.rects.clone(),
        )))
    }
}

/// bounds draws the head, the lines and the foot of the room in the seat and returns the bounds of the element name.
fn bounds(app: &mut TestAppContext, name: &str) -> Option<Bounds<Pixels>> {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let spec = json!({"kind": "Column", "props": {"fill": true}, "children": [
        {"kind": "Row", "props": {"band": "head"}, "children": [{"kind": "Button", "expose": "room.stop", "props": {"label": "대화 멈추기"}}]},
        {"kind": "Column", "props": {"fill": true, "scroll": "y", "band": "lines"}, "children": [{"kind": "Text", "props": {"text": "아직 대화가 없습니다."}}]},
        {"kind": "Column", "props": {"band": "foot"}, "children": [{"kind": "Button", "expose": "room.send", "props": {"label": "전송"}}]}]});
    let binder = Rc::new(Binder::default());
    let mut surface =
        SpecSurface::new("probe", "tab-1", &spec.to_string(), DEFAULT_UI_CAPS).unwrap();
    surface.offer(
        "ui.state",
        json!({"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}),
        Box::new(|_| {}),
    );
    surface.frame();
    let press = SpecPress::new(|_, _, _, _, _, _| {});
    let rects = SpecRects::default();
    let dispatcher = SpecDispatcher::new(
        "gpuikit",
        Rc::new(|_| {}),
        vec![generated_spec_kinds(binder.clone(), look(), press)],
    )
    .placed(rects.clone());
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view({
        let (binder, rects) = (binder.clone(), rects.clone());
        move |_, _| Seat {
            binder,
            surface,
            dispatcher,
            rects,
        }
    });
    // The first frame gives the root its seat and the leaves their sizes, the next frames place the tree at the rects of the engine.
    for _ in 0..4 {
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
        .and_then(|element| element.bounds)
}

/// The foot band of a room whose lines are a Column of fill ends at the bottom of the seat, and the head stays at its top.
#[gpui_kit::test]
fn the_foot_of_a_spec_surface_stands_at_the_bottom_of_its_seat(app: &mut TestAppContext) {
    let send = bounds(app, "room.send").expect("the send button draws");
    let stop = bounds(app, "room.stop").expect("the stop button draws");
    assert!(
        stop.top() < px(60.),
        "the head starts at {:?}, not at the top of the seat",
        stop.top()
    );
    assert!(
        send.bottom() > px(SEAT.1 - 40.),
        "the send button ends at {:?}, above the bottom of the seat of {}: the root does not fill its seat",
        send.bottom(),
        SEAT.1
    );
}
