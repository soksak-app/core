//! The frame of a component test: a window of the GPUI test platform whose root element draws the elements that a test builds,
//! and the element tree that the binder holds after that frame ([gpuikit decisions](../../../../docs/spec/hosts.md#gpuikit-decisions)).

// Each test binary that includes the frame uses a part of it.
#![allow(dead_code)]

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Bounds, Context, IntoElement, Modifiers, ParentElement, Pixels, Point, Render,
    TestAppContext, VisualTestContext, Window,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::read_font_families,
    components_binder::Root,
};

type Build = Box<dyn Fn(&Rc<Binder>) -> AnyElement>;

/// Page draws the root element of its window with the elements that build returns.
struct Page {
    binder: Rc<Binder>,
    build: Build,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child((self.build)(&self.binder))
    }
}

/// Frame holds the test context of the window of a drawn page.
pub struct Frame {
    cx: VisualTestContext,
}

impl Frame {
    /// press runs the press handler of element in the window, as a press of a person runs it.
    pub fn press(&mut self, element: &Element) {
        let press = element
            .press
            .clone()
            .unwrap_or_else(|| panic!("element {} takes no press", element.name));
        self.cx.update(|window, cx| press(window, cx));
    }

    /// draw_next_frame waits for pending input updates, then paints and records the next frame.
    pub fn draw_next_frame(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// painted_quads returns the quads of the last rendered frame.
    pub fn painted_quads(&mut self) -> Vec<gpui_kit::Quad> {
        self.cx.update(|window, _| window.painted_quads())
    }

    /// hover moves the pointer to at and lets the window draw the frame that follows, as a pointer that stands there does.
    pub fn hover(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.run_until_parked();
    }

    /// assert_size asserts that a size of the layout is points within one device pixel of the window: GPUI rounds each edge of an
    /// element to the device pixels, so a size whose edges stand on fractions of a device pixel differs by up to one of them.
    pub fn assert_size(&mut self, measured: Pixels, points: f32) {
        let scale = self.cx.update(|window, _| window.scale_factor());
        let measured = f32::from(measured);
        assert!(
            (measured - points).abs() <= 1. / scale,
            "the size {measured} is not {points} within one device pixel of {scale}"
        );
    }
}

/// draw opens a window whose page draws the elements of build and draws one frame of it. It returns the binder of the window, whose
/// tree holds the elements of that frame, and the frame.
pub fn draw(build: impl Fn(&Rc<Binder>) -> AnyElement + 'static) -> (Rc<Binder>, Frame) {
    let app = TestAppContext::single();
    app.update(|cx| read_font_families(cx));
    draw_in(app, build)
}

/// draw_in draws as draw does in a window of app, whose font families were read on this thread.
pub fn draw_in(
    mut app: TestAppContext,
    build: impl Fn(&Rc<Binder>) -> AnyElement + 'static,
) -> (Rc<Binder>, Frame) {
    let binder = Rc::new(Binder::default());
    let page_binder = binder.clone();
    let window = {
        let (_, cx) = app.add_window_view(|_, _| Page {
            binder: page_binder,
            build: Box::new(build),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.window_handle()
        })
    };
    let cx = VisualTestContext::from_window(window, &app);
    (binder, Frame { cx })
}

/// find returns the element of name at index in the tree of the last frame.
pub fn find(binder: &Binder, name: &str, index: usize) -> Element {
    binder
        .tree()
        .into_iter()
        .find(|element| element.name == name && element.index == index)
        .unwrap_or_else(|| panic!("the tree holds no element {name} at index {index}"))
}

/// rect returns the bounds of element, which a test expects in the layout.
pub fn rect(element: &Element) -> Bounds<Pixels> {
    element
        .bounds
        .unwrap_or_else(|| panic!("element {} has no bounds", element.name))
}
