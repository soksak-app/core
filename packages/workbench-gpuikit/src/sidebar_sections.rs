//! The sections of the drawn sidebars of the shown space ([sections](../../../docs/spec/plugins.md#sections)): the sidebars that the
//! frame draws with their sections, whose section surfaces `<space id>/<sidebar id>/<section id>` the placement holds a seat for
//! ([section seats](../../../docs/spec/native-surfaces.md#section-seats)).

use gpui_kit::{Pixels, Size};

use crate::shell::Model;

/// DrawnSidebar is a sidebar of the shown space: its id, `left`, `right`, `top`, `bottom` or `<card>:<side>`.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnSidebar {
    pub sidebar: String,
}

impl Model {
    /// drawn_sidebars returns the sidebars of the shown space on the plane of the size plane in workbench order. The shape of the
    /// call stands before its behavior, which no sidebar has yet.
    pub fn drawn_sidebars(
        &self,
        _plane: Option<Size<Pixels>>,
    ) -> Result<Vec<DrawnSidebar>, String> {
        Ok(Vec::new())
    }
}
