//! The place of a menu (docs/spec/example-model.md, Menus): the box of a menu at its anchor inside a window, for the picker and the notice
//! center. Every length is in points.

use serde::{Deserialize, Serialize};

/// Rect is a box by its left top corner and its size.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Size is the size of a menu or of a window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

/// Align names the edge of the anchor on which the same edge of the menu stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    End,
}

/// Menu is a menu of its natural size at an anchor: gap is the distance to the anchor and inside the least distance to the window edges.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menu {
    pub anchor: Rect,
    pub size: Size,
    pub window: Size,
    pub align: Align,
    pub gap: f64,
    pub inside: f64,
}

/// place gives the box of a menu. It stands below its anchor, or above it when it has no room below and more room above. A menu higher
/// than that room or wider than the window is cut to it, and a menu that leaves the window on a side is moved inside.
pub fn place(menu: &Menu) -> Result<Rect, String> {
    let Menu {
        anchor,
        size,
        window,
        align,
        gap,
        inside,
    } = *menu;
    for (name, length) in [
        ("anchor.w", anchor.w),
        ("anchor.h", anchor.h),
        ("size.w", size.w),
        ("size.h", size.h),
        ("window.w", window.w),
        ("window.h", window.h),
        ("gap", gap),
        ("inside", inside),
    ] {
        if length < 0.0 {
            return Err(format!("{name} is below 0"));
        }
    }
    let bottom = anchor.y + anchor.h;
    let w = size.w.min(window.w - 2.0 * inside).max(0.0);
    let below = window.h - inside - (bottom + gap);
    let above = anchor.y - gap - inside;
    let up = size.h > below && above > below;
    let h = size.h.min(if up { above } else { below }).max(0.0);
    let aligned = match align {
        Align::Start => anchor.x,
        Align::End => anchor.x + anchor.w - w,
    };
    Ok(Rect {
        x: aligned.max(inside).min(window.w - inside - w),
        y: if up {
            anchor.y - gap - h
        } else {
            bottom + gap
        },
        w,
        h,
    })
}
