//! The activity component of the gpuikit workbench: the icon of the activity of a project or a space
//! ([drawing](../../../docs/spec/activity.md#drawing)). Its color, its size and its gap to the name beside it follow the declared
//! shares of the text size, so every holder keeps one ratio.

use std::rc::Rc;

use gpui_kit::{App, IntoElement, Pixels, RenderOnce, Rgba, SharedString, Window};

use crate::{
    binder::Binder,
    components::{Icon, Palette},
    components_binder::Bound,
    declarations::declarations,
};

/// activity_color returns the color of the icon of the activity activity: the focus color for attention, the fail color for failed,
/// the rail for running and the muted color for idle. The error color belongs to the display of errors, so no activity takes it.
pub fn activity_color(palette: &Palette, activity: &str) -> Rgba {
    match activity {
        "attention" => palette.focus,
        "failed" => palette.fail,
        "running" => palette.rail,
        "idle" => palette.muted,
        other => panic!("workbench.json declares no activity {other}"),
    }
}

/// activity_mark returns the side of the icon of an activity beside a name of the text size text and the gap between the icon and
/// the name: the chrome shares activity-icon-em and activity-gap-em of the text size.
pub fn activity_mark(text: Pixels) -> (Pixels, Pixels) {
    let declared = declarations();
    let em = |name: &str| {
        let token = declared.token(name);
        token
            .strip_suffix("em")
            .and_then(|number| number.parse::<f32>().ok())
            .unwrap_or_else(|| {
                panic!("workbench.json: chrome token {name} is {token:?}, not a share in em")
            })
    };
    (text * em("activity-icon-em"), text * em("activity-gap-em"))
}

/// ActivityIcon is the icon of the activity of a project or a space: an image of the side size with the declared name of the activity
/// as its label, recorded as the element of its name with the role img.
#[derive(IntoElement)]
pub struct ActivityIcon {
    binder: Rc<Binder>,
    name: SharedString,
    activity: SharedString,
    size: Pixels,
    palette: Palette,
}

impl ActivityIcon {
    /// new returns the icon of the activity activity, which `workbench.json` declares, as the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        activity: impl Into<SharedString>,
        size: Pixels,
        palette: Palette,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            activity: activity.into(),
            size,
            palette,
        }
    }
}

impl RenderOnce for ActivityIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = activity_color(&self.palette, &self.activity);
        let icon = Icon::new(format!("activity-{}", self.activity), self.size, color)
            .drawn("16", "activity-stroke");
        Bound::new(self.binder, self.name, icon).role("img")
    }
}
