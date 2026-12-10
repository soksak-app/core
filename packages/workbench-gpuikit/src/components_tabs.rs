//! The box where a drop lands in the gpuikit workbench; the project and space tabs are the generated chips of the spec.

use std::rc::Rc;

use gpui_kit::{App, IntoElement, Pixels, RenderOnce, SharedString, Styled, Window, div};

use crate::{
    binder::Binder,
    components::{FrameLook, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
};

/// DropZone is the box where a drop lands, over the cards of the stage: the area of the drop in the focus color mixed at drop-mix,
/// with the radius radius of a card and the focus border border. It is the element of its name with the role group.
#[derive(IntoElement)]
pub struct DropZone {
    binder: Rc<Binder>,
    name: SharedString,
    origin: (Pixels, Pixels),
    size: (Pixels, Pixels),
    radius: Pixels,
    border: Pixels,
    look: FrameLook,
}

impl DropZone {
    /// new returns the drop box of the element name name at origin with the size size.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        (origin, size): ((Pixels, Pixels), (Pixels, Pixels)),
        (radius, border): (Pixels, Pixels),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            origin,
            size,
            radius,
            border,
            look,
        }
    }
}

impl RenderOnce for DropZone {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let zone = div()
            .absolute()
            .left(self.origin.0)
            .top(self.origin.1)
            .w(self.size.0)
            .h(self.size.1)
            .rounded(self.radius)
            .bg(mix(
                p.focus,
                declarations().share("drop-mix"),
                transparent(),
            ))
            .border(self.border)
            .border_color(p.focus);
        Bound::new(self.binder, self.name, zone).role("group")
    }
}
