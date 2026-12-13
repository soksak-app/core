//! The top layer of a window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)): the parts of the workbench that lie
//! above the native views, the selection layer, the error toasts, the notice center and the debug panel. Each drawn object of a
//! part records its box and the corner radius of its look as an item of the top layer
//! ([TopShape](crate::components_top::TopShape)), which the placement sends as
//! `topLayer`; a part of a card stays in the base layer under the cover of a dialog surface ([Part]). Before the host opened the top layer
//! of the window, the view of the window draws the parts; once the host opened it, the view of the layer ([TopView]) draws them
//! in the window of the layer, with the state of the shell of the window and a binder of its own, whose elements follow those of
//! the window in its tree.

use std::rc::Rc;

use gpui_kit::{Context, Entity, IntoElement, Render, Window};

use crate::{binder::Binder, shell::Shell};

/// Part is a part of the top layer of a window, by its owner: the selection layer, the shown layers of spec tabs and the drop target
/// and the chip ghost of a chip drag belong to their cards, and the error toasts, the
/// notice center and the debug view belong to the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Picker,
    SpecLayers,
    LayerDrop,
    Toasts,
    Notices,
    Debug,
}

impl Part {
    /// lies_in_the_layer tells whether the part lies in the top layer of a window whose workbench a dialog surface covers when
    /// covered is true. The top layer keeps the stacking order of the window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)):
    /// a part of a card lies under the cover and the view of the dialog, so it stays in the base layer, and the parts of the window
    /// lie above the cover.
    pub fn lies_in_the_layer(self, covered: bool) -> bool {
        match self {
            Part::Picker | Part::SpecLayers | Part::LayerDrop => !covered,
            Part::Toasts | Part::Notices | Part::Debug => true,
        }
    }
}

/// TopView is the view of the top layer of a window, which the root of the window of the layer holds: it draws the parts of the
/// top layer of the shell of the window and draws again each time the shell does. The host ends the window of the layer while the
/// layer draws nothing ([life](../../../docs/spec/native-surfaces.md#top-layer)); the view ends with it and leaves the parts to the
/// window of the shell again, until the next window of the layer opens.
pub struct TopView {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
}

impl TopView {
    /// new returns the view of the top layer of shell, which the shell leaves the parts of the top layer to until the view ends.
    pub fn new(shell: Entity<Shell>, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        cx.on_release(|view, cx| {
            let binder = view.binder.clone();
            view.shell
                .update(cx, |shell, cx| shell.detach_layer(&binder, cx));
        })
        .detach();
        let binder = shell.update(cx, |shell, cx| shell.attach_layer(cx));
        Self { shell, binder }
    }
}

impl TopView {
    /// set_shell makes shell, the shell of a workbench that started again in the window, the shell whose parts the view draws.
    pub fn set_shell(&mut self, shell: Entity<Shell>, cx: &mut Context<Self>) {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        self.binder = shell.update(cx, |shell, cx| shell.attach_layer(cx));
        self.shell = shell;
        cx.notify();
    }
}

impl Render for TopView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shell
            .update(cx, |shell, cx| shell.draw_top(window, cx))
    }
}
