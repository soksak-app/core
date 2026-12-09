//! A window of the GPUI test platform that draws components under the root of the binder, for the tests of the component set.

// Each test binary that includes the window uses a part of it.
#![allow(dead_code)]

use std::rc::Rc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, base::input::InputState, div, px,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{FrameLook, Palette, read_font_families},
    components_binder::Root,
};

/// Draw gives the components of a page over the input states of the page.
type Draw = dyn Fn(&Rc<Binder>, &[Entity<InputState>]) -> Vec<AnyElement>;

/// Page draws the components that its draw function gives, in a column of the width width under the root of the window.
struct Page {
    binder: Rc<Binder>,
    inputs: Vec<Entity<InputState>>,
    width: f32,
    draw: Box<Draw>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone()).child(
            div()
                .w(px(self.width))
                .flex()
                .flex_col()
                .items_start()
                .children((self.draw)(&self.binder, &self.inputs)),
        )
    }
}

/// draw opens a window with count input states whose page, width wide, draws the components of draw, draws a frame and returns the
/// binder, the input states and the window.
pub fn draw(
    app: &mut TestAppContext,
    (count, width): (usize, f32),
    draw: impl Fn(&Rc<Binder>, &[Entity<InputState>]) -> Vec<AnyElement> + 'static,
) -> (Rc<Binder>, Vec<Entity<InputState>>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    // A component of a font stack reads the font families of the text system, which a window reads before it draws, as the shell does.
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let (page, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Page {
            binder,
            inputs: (0..count)
                .map(|_| cx.new(|cx| InputState::new(window, cx)))
                .collect(),
            width,
            draw: Box::new(draw),
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let inputs = cx.update(|_, cx| page.read(cx).inputs.clone());
    (binder, inputs, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
pub fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// named returns the elements of the name name of the last frame.
pub fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// press runs the press handler of element, as an element request does.
pub fn press(cx: &mut VisualTestContext, element: &Element) {
    let press = element
        .press
        .clone()
        .expect("the element has a press handler");
    cx.update(|window, cx| press(window, cx));
}

/// frame_look returns the look of the frame chrome of the theme midnight in the dark mode at the text size 13 and the frame factor
/// frame.
pub fn frame_look(frame: f32) -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame,
    }
}
