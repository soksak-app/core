//! The shell is the view of a window of the workbench: it holds the binder of the window and draws the screens of the window into
//! its root element ([gpuikit workbench](../../../docs/spec/hosts.md#gpuikit-workbench)).

use std::rc::Rc;

use gpui_kit::{Context, IntoElement, Render, Window};

use crate::{binder::Binder, components_binder::Root};

/// Shell is the root view of a window of the workbench.
pub struct Shell {
    binder: Rc<Binder>,
}

impl Shell {
    /// new returns the shell of a window, whose elements record into binder.
    pub fn new(binder: Rc<Binder>) -> Self {
        Self { binder }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone())
    }
}
