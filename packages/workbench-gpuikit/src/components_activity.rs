//! The activity component of the gpuikit workbench: the icon of the activity of a project or a space, the generated activityIcon
//! ([drawing](../../../docs/spec/activity.md#drawing)). Its color, its size and its gap to the name beside it follow the declared
//! shares of the text size, so every holder keeps one ratio.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window, div,
};

use crate::{
    binder::Binder,
    components::{Icon, Look, Tipped},
    components_binder::Bound,
    declarations::declarations,
};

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

// generated:begin activityIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// ActivityIcon is the activity glyph before the name of a tab, a group header, a space tab or a project tab: attention, failed, running or
/// idle, with the activity name as label and tooltip: the image of its element name and its key, recorded with the role img, named and
/// tipped by its label, the icon of activity of the table of the spec at the share activity-icon-em of the text text of its holder, in the
/// color of its activity; it runs no command.
#[derive(IntoElement)]
pub struct ActivityIcon {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    activity: SharedString,
    label: SharedString,
    text: Pixels,
    look: Look,
}

impl ActivityIcon {
    /// new returns the icon of activity of the holder key as the element name name, named by label, at the share of text, in look.
    pub fn new(
        binder: &Rc<Binder>,
        (name, key): (impl Into<SharedString>, impl Into<SharedString>),
        activity: impl Into<SharedString>,
        label: impl Into<SharedString>,
        text: Pixels,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            activity: crate::components::choice_or(
                "activityIcon",
                "activity",
                activity.into(),
                "idle",
                &["attention", "failed", "running", "idle"],
            ),
            label: label.into(),
            text,
            look,
        }
    }
}

impl RenderOnce for ActivityIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (size, _) = activity_mark(self.text);
        let icon = match &*self.activity {
            "failed" => "activity-failed",
            "running" => "activity-running",
            "idle" => "activity-idle",
            _ => "activity-attention",
        };
        let mut color = self.look.palette.muted;
        if &*self.activity == "attention" {
            color = self.look.palette.focus;
        }
        if &*self.activity == "failed" {
            color = self.look.palette.fail;
        }
        if &*self.activity == "running" {
            color = self.look.palette.rail;
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let image = crate::components::accessible(div().id(id), "img", self.label.clone())
            .tipped(self.label, self.look)
            .child(Icon::new(icon, size).text_color(color).drawn("activity"));
        Bound::new(self.binder, self.name, image)
            .item(self.key)
            .role("img")
    }
}

// generated:end activityIcon
