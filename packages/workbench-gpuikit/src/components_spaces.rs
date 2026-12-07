//! The space row component of the gpuikit workbench: the row of the spaces of a project, which holds a tab for each space and the
//! button that adds a space.

use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window, div, px,
};

use crate::components::FrameLook;

/// space_row_height returns the height of the row of the spaces: the space tab, the vertical padding above and below it and the line
/// under the row, in whole points.
pub fn space_row_height(look: &FrameLook) -> Pixels {
    let high = look.length("space-tab-h") + look.length("space-tabs-pad-y") * 2. + look.palette.bw;
    px(f32::from(high).round())
}

/// SpaceRow is the row of the spaces of a project, width wide: a band of bg1 with the line under it, whose children are the tabs of
/// the spaces and the button that adds a space.
#[derive(IntoElement)]
pub struct SpaceRow {
    width: Pixels,
    look: FrameLook,
    children: Vec<AnyElement>,
}

impl SpaceRow {
    pub fn new(width: Pixels, look: FrameLook) -> Self {
        Self {
            width,
            look,
            children: Vec::new(),
        }
    }

    /// part adds part, a space tab or the add button, as the next child of the row: a page composes the row through it, because a
    /// page names no trait that adds a child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for SpaceRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SpaceRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let look = self.look;
        let p = look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .w(self.width)
            .h(space_row_height(&look))
            .py(look.length("space-tabs-pad-y"))
            .px(look.length("space-tabs-pad-x"))
            .gap(look.length("space-tabs-gap"))
            .bg(p.bg1)
            .border_b(p.bw)
            .border_color(p.line)
            .children(self.children)
    }
}
