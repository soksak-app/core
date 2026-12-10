//! The activity component of the gpuikit workbench: the icon of the activity of a project or a space
//! ([drawing](../../../docs/spec/activity.md#drawing)). Its color, its size and its gap to the name beside it follow the declared
//! shares of the text size, so every holder keeps one ratio.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Rgba, Role,
    SharedString, StatefulInteractiveElement, Window, base::TestSupportExt, div,
};

use crate::{
    binder::Binder,
    components::{Icon, Look, Palette, Tipped},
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
        other => crate::components::fell_back(
            format!("workbench.json declares no activity {other}"),
            palette.muted,
        ),
    }
}

/// activity_mark returns the side of the icon of an activity beside a name of the text size text and the gap between the icon and
/// the name: the chrome shares activity-icon-em and activity-gap-em of the text size.
pub fn activity_mark(text: Pixels) -> (Pixels, Pixels) {
    let declared = declarations();
    let em = |name: &str| {
        let token = declared.token(name);
        match token.strip_suffix("em").map(str::parse::<f32>) {
            Some(Ok(share)) => share,
            _ => crate::components::fell_back(
                format!("workbench.json: chrome token {name} is {token:?}, not a share in em"),
                if name == "activity-icon-em" { 1. } else { 0. },
            ),
        }
    };
    (text * em("activity-icon-em"), text * em("activity-gap-em"))
}

/// ActivityIcon is the icon of the activity of a tab, a group card, a space or a project: an image of the side size in the color of
/// the activity with the declared name of the activity as its accessible name and its [Tooltip](crate::components::Tooltip),
/// recorded as the element of its name with the role img; it runs no command.
#[derive(IntoElement)]
pub struct ActivityIcon {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    activity: SharedString,
    size: Pixels,
    look: Look,
}

impl ActivityIcon {
    /// new returns the icon of the activity activity, which `workbench.json` declares, of the holder key as the element name name,
    /// in look.
    pub fn new(
        binder: &Rc<Binder>,
        (name, key): (impl Into<SharedString>, impl Into<SharedString>),
        activity: impl Into<SharedString>,
        size: Pixels,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            activity: activity.into(),
            size,
            look,
        }
    }
}

impl RenderOnce for ActivityIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = activity_color(&self.look.palette, &self.activity);
        let icon =
            Icon::new(format!("activity-{}", self.activity), self.size, color).drawn("activity");
        let label = declarations().activity_name(&self.activity).to_string();
        let image = div()
            .id(ElementId::Name(
                format!("{}/{}", self.name, self.key).into(),
            ))
            .test_support()
            .role(Role::Image)
            .aria_label(label.clone())
            .tipped(label, self.look)
            .child(icon);
        Bound::new(self.binder, self.name, image).role("img")
    }
}
