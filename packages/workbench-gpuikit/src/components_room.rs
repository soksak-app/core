//! The room components of the gpuikit workbench: the parts of the room of the clubhouse plugin, which is a bundled plugin, so the
//! workbench draws them from code that `scripts/generate-components.mjs` writes from `docs/spec/components/room.json`, as the page
//! does.

use gpui_kit::{App, IntoElement, RenderOnce, SharedString, Styled, Window, div};

use crate::components::FrameLook;

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

/// RoomStateDot is the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its
/// session is open, none without an open session, in the tone of state.
#[derive(IntoElement)]
pub struct RoomStateDot {
    state: SharedString,
    look: FrameLook,
}

impl RoomStateDot {
    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            state: state.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for RoomStateDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (fill, ring) = match self.state.as_ref() {
            "work" => (self.look.palette.rail, crate::components::transparent()),
            "wait" => (self.look.palette.warn, crate::components::transparent()),
            "idle" => (self.look.palette.edge, crate::components::transparent()),
            "none" => (crate::components::transparent(), self.look.palette.muted),
            _ => (self.look.palette.edge, crate::components::transparent()),
        };
        let diameter = self.look.step("u-3");
        div()
            .flex_none()
            .size(diameter)
            .rounded_full()
            .bg(fill)
            .border(self.look.palette.bw)
            .border_color(ring)
    }
}

// generated:end roomStateDot
