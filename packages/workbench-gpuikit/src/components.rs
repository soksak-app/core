//! The shared base of the component set of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)):
//! the declared measures, tokens and icons that every component reads from `workbench.json`, the colors of the applied theme, the
//! font stacks read as the families that GPUI resolves and the declared icon. A component takes each measure from the declaration
//! that the page workbench reads as a CSS token, so no component keeps a constant that repeats a declaration.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet},
};

use gpui_kit::{
    App, AppContext, AssetSource, BoxShadow, Context, Div, ElementId, FocusHandle, FontFallbacks,
    FontWeight, Global, InteractiveElement, IntoElement, ParentElement, Pixels, Render, RenderOnce,
    Rgba, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled,
    Transformation, Window, WindowId,
    base::{ObservedElement, TestSupportExt, Tooltip as TooltipBase, TypographyTokens},
    div, img, point,
    prelude::FluentBuilder,
    px, radians, svg,
};
use serde_json::Value;
use svgtypes::FontFamily;

use crate::declarations::{declarations, rgba};

/// The prefix of the asset path of a declared icon, which [DeclaredIcons] serves.
const ICON_PATH: &str = "icons/";

/// The prefix of the asset path of a map of the cards of a plane, which [DeclaredIcons] serves.
const MAP_PATH: &str = "map/";

/// The prefix of the asset path of the icon of a plugin, which [DeclaredIcons] serves.
const PLUGIN_PATH: &str = "plugin/";

/// plugin_icon returns the asset path of the icon of a plugin whose manifest declares the SVG elements elements for a 16×16 view
/// box ([plugin.json](../../../docs/spec/plugins.md#pluginjson)). The elements come from the manifest and not from `workbench.json`,
/// so the path carries them in hexadecimal and the asset source needs no record of the loaded plugins.
pub fn plugin_icon(elements: &str) -> String {
    format!("{PLUGIN_PATH}{}.svg", hex::encode(elements))
}

/// plugin_icon_svg returns the SVG document of the icon of a plugin whose elements the part of a [plugin_icon] path after its prefix
/// and before `.svg` encodes, as an item of the picker draws an icon (`.picker__item svg` of the page workbench): on the box 16,
/// without a fill, stroked in the current color at the named stroke `icon` of `iconStrokes` with round caps and joins. The box 16 is the
/// box of the icon of a plugin manifest, not of a declared icon.
fn plugin_icon_svg(encoded: &str) -> Result<String, String> {
    let elements = hex::decode(encoded)
        // silent: a path that is no hexadecimal text is refused below with the path.
        .ok()
        // silent: elements that are no UTF-8 are refused below with the path.
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| format!("{PLUGIN_PATH}{encoded}.svg is no plugin icon path plugin/<hexadecimal UTF-8 elements>.svg"))?;
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{elements}</svg>"#,
        declarations().icon_stroke("icon")
    ))
}

/// The view box of a map of the cards of a plane, 16 by 10 (fillPicker of packages/workbench/picker-layer.js).
const MAP_BOX: (f64, f64) = (16., 10.);

/// plane_map returns the asset path of the map of a plane of width by height whose cards stand at rects, `(x, y, w, h)` in the
/// plane, with the card at own filled: the heading of a group of the space apps draws it
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
pub fn plane_map(
    rects: &[(f64, f64, f64, f64)],
    (width, height): (f64, f64),
    own: usize,
) -> String {
    let (sx, sy) = (MAP_BOX.0 / width, MAP_BOX.1 / height);
    let rects = rects
        .iter()
        .map(|(x, y, w, h)| format!("{:.2},{:.2},{:.2},{:.2}", x * sx, y * sy, w * sx, h * sy))
        .collect::<Vec<_>>()
        .join(";");
    format!("{MAP_PATH}{own}/{rects}.svg")
}

/// map_svg returns the SVG document of the map path, the part of a [plane_map] path after its prefix and before `.svg`: the outline
/// of each card in the current color at the named stroke `picker-group`, the card at the index of the path filled.
fn map_svg(path: &str) -> Result<String, String> {
    let refused = || format!("{MAP_PATH}{path}.svg is no map path map/<own>/<x,y,w,h;…>.svg");
    let (own, rects) = path.split_once('/').ok_or_else(refused)?;
    let own: usize = own.parse().map_err(|_| refused())?;
    let mut elements = String::new();
    for (index, rect) in rects.split(';').enumerate() {
        let numbers = rect
            .split(',')
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| refused())?;
        let [x, y, w, h] = numbers[..] else {
            return Err(refused());
        };
        let fill = if index == own { "currentColor" } else { "none" };
        elements.push_str(&format!(
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx=".6" fill="{fill}"/>"#
        ));
    }
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}" height="{1}" viewBox="0 0 {0} {1}" fill="none" stroke="currentColor" stroke-width="{2}">{elements}</svg>"#,
        MAP_BOX.0,
        MAP_BOX.1,
        declarations().icon_stroke("picker-group")
    ))
}

/// chrome_color is the declared chrome color name of workbench.json, the same in every theme, as mark-fg (F1987-34.05).
pub fn chrome_color(name: &str) -> Rgba {
    gpui_kit::rgba(declarations().rgba(name))
}

/// hue_color is the color of the hue of the hash of text at the shares saturation and lightness, `hsl(hue saturation lightness)`, as
/// the mark of a project draws the hue of its id (docs/spec/projects.md#mark).
pub fn hue_color(text: &str, saturation: f32, lightness: f32) -> Rgba {
    let (saturation, lightness) = (f64::from(saturation), f64::from(lightness));
    let chroma = (1. - (2. * lightness - 1.).abs()) * saturation;
    let hp = f64::from(hue(text)) / 60.;
    let x = chroma * (1. - (hp % 2. - 1.).abs());
    let m = lightness - chroma / 2.;
    let (r, g, b) = match hp as u32 {
        0 => (chroma, x, 0.),
        1 => (x, chroma, 0.),
        2 => (0., chroma, x),
        3 => (0., x, chroma),
        4 => (x, 0., chroma),
        _ => (chroma, 0., x),
    };
    let channel = |value: f64| ((value + m) * 255.).round() as u32;
    gpui_kit::rgb((channel(r) << 16) | (channel(g) << 8) | channel(b))
}

/// hue is the hue of a text in degrees, the hash of the design (`pIcon`): it folds the first UTF-16 code unit of each code point of
/// the text with the multiplier 31 modulo 360.
pub fn hue(text: &str) -> u32 {
    text.chars().fold(0, |hue, c| {
        // platform unit: the hue of the design (`pIcon`) folds the first UTF-16 code unit of each code point, as JavaScript reads a string.
        let unit = c.encode_utf16(&mut [0; 2])[0];
        (hue * 31 + u32::from(unit)) % 360
    })
}

/// hex reads a color in the notation `#rrggbb` or `#rrggbbaa`.
pub fn hex(text: &str) -> Result<Rgba, String> {
    rgba(text).map(gpui_kit::rgba)
}

/// project_tint returns the color of the project record, which a project tab is in front on, and None for a project of no color: the
/// tint of ProjectTab and ProjectColumnTab of docs/spec/components/home.json.
pub fn project_tint(record: &Value) -> Option<Rgba> {
    record
        .get("color")
        .and_then(Value::as_str)
        // silent: a stored color that is no hex color draws the project without a tint, as the page.
        .and_then(|color| hex(color).ok())
}

/// Palette is the colors of the applied theme in its mode, the tokens that the page workbench sets on its root, and the border
/// width of the theme (`--bw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Rgba,
    pub card: Rgba,
    pub fg: Rgba,
    pub muted: Rgba,
    pub edge: Rgba,
    pub rule: Rgba,
    pub rail: Rgba,
    pub focus: Rgba,
    pub no: Rgba,
    pub fail: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub bg0: Rgba,
    pub bg1: Rgba,
    pub bg2: Rgba,
    pub bg4: Rgba,
    pub line: Rgba,
    pub line2: Rgba,
    pub fg2: Rgba,
    pub fg3: Rgba,
    pub acc_soft: Rgba,
    /// fg2_inv is the inverted secondary foreground, the secondary text on an inverted surface that fg fills
    /// ([theme](../../../docs/spec/settings.md#theme)).
    pub fg2_inv: Rgba,
    /// member_0 to member_5 are the member palette, the fill of a Card of a member color
    /// ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)).
    pub member_0: Rgba,
    pub member_1: Rgba,
    pub member_2: Rgba,
    pub member_3: Rgba,
    pub member_4: Rgba,
    pub member_5: Rgba,
    /// acc_fg is the text color on the accent rail ([controls](../../../docs/spec/settings.md#controls)).
    pub acc_fg: Rgba,
    pub bw: Pixels,
    /// r is the radius of a card of the theme (`--r`).
    pub r: Pixels,
    /// gap is the gap between two cards, the gap setting; 0 when the cards share one line.
    pub gap: Pixels,
    /// font is the id of the font of the font setting, a font of the declaration (`--font`).
    pub font: &'static str,
    /// mode is the mode of the colors, `dark` or `light`, which names the chrome value of a mode color `<name>-<mode>`
    /// (F1987-6.24).
    pub mode: &'static str,
}

impl Palette {
    /// declared returns the colors of the theme theme in the mode mode (`dark` or `light`), with the border width, the radius, the gap
    /// and the font of the theme.
    pub fn declared(theme: &str, mode: &str) -> Result<Self, String> {
        let declarations = declarations();
        let color = |token: &str| {
            declarations
                .theme_color(theme, mode, token)
                .map(gpui_kit::rgba)
        };
        let rail = color("rail")?;
        let mode = match mode {
            "dark" => "dark",
            "light" => "light",
            other => return Err(format!("the palette has no mode {other}")),
        };
        Ok(Palette {
            bg: color("bg")?,
            card: color("card")?,
            fg: color("fg")?,
            muted: color("muted")?,
            edge: color("edge")?,
            rule: color("rule")?,
            rail,
            focus: color("focus")?,
            no: color("no")?,
            fail: color("fail")?,
            ok: color("ok")?,
            warn: color("warn")?,
            bg0: color("bg0")?,
            bg1: color("bg1")?,
            bg2: color("bg2")?,
            bg4: color("bg4")?,
            line: color("line")?,
            line2: color("line2")?,
            fg2: color("fg2")?,
            fg3: color("fg3")?,
            acc_soft: color("acc-soft")?,
            fg2_inv: color("fg2-inv")?,
            member_0: color("member-0")?,
            member_1: color("member-1")?,
            member_2: color("member-2")?,
            member_3: color("member-3")?,
            member_4: color("member-4")?,
            member_5: color("member-5")?,
            acc_fg: accent_foreground(rail),
            bw: px(declarations.theme_shape(theme, "bw")?),
            r: px(declarations.theme_shape(theme, "r")?),
            gap: px(declarations.theme_shape(theme, "gap")?),
            font: declarations
                .theme_shape_value(theme, "font")?
                .as_str()
                .ok_or_else(|| format!("workbench.json: theme {theme} shape font is no text"))?,
            mode,
        })
    }

    /// font_token returns the font stack of the font theme token name, as the settings set it on the root
    /// ([theme tokens](../../../docs/spec/settings.md#theme-tokens)): `font` is the font of the font setting, `font-mono` the
    /// font mono-system, and `set-preview-font` the font setting when it is a mono font, else mono-system. Another name draws the
    /// font of the setting and queues its error once.
    pub fn font_token(&self, name: &str) -> FontStack {
        let declared = declarations();
        let id = match name {
            "font" => self.font,
            "font-mono" => "mono-system",
            "set-preview-font" if self.font.starts_with("mono-") => self.font,
            "set-preview-font" => "mono-system",
            other => {
                draw_error(format!("{other} is no font theme token"));
                self.font
            }
        };
        FontStack::declared(declared.font_stack(id))
    }

    /// gutter is the whole gap between two cards, twice the half gap (`--gutter`, F1987-61.04).
    pub fn gutter(&self) -> Pixels {
        self.half_gap() * 2.
    }

    /// bw_back is the border width back, the margin by which a card stands over the line of the card before it (`--bw-back`).
    pub fn bw_back(&self) -> Pixels {
        -self.bw
    }

    /// half_gap is half the distance between two adjacent cards (`--half-gap`, halfGap of packages/workbench/settings.js): half the
    /// gap, and at the seam, the gap 0, half the border width, so the cards stand one line apart and that line is the border they share.
    pub fn half_gap(&self) -> Pixels {
        match self.gap == Pixels::ZERO {
            true => self.bw / 2.,
            false => self.gap / 2.,
        }
    }

    /// chip_on is the fill of a chosen choice: rail mixed with transparent at the alpha step alpha-3 (`--chip-on`).
    pub fn chip_on(&self) -> Rgba {
        mix(self.rail, declarations().number("alpha-3"), transparent())
    }
}

/// Look is what the components draw with besides the declarations: the colors of the applied theme and the text size setting
/// (`--size`), from which the frame text sizes follow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub palette: Palette,
    pub size: f32,
}

impl Look {
    /// scaled returns the look of the content of a card whose card factor is factor: the content of a card draws at its effective
    /// factor, the frame factor of this look times the card factor ([rendering](../../../docs/spec/text-size.md#rendering)).
    pub fn scaled(&self, factor: f32) -> Look {
        Look {
            palette: self.palette,
            size: self.size * factor,
        }
    }

    /// unframed returns the frame look of look at the frame factor 1, the look of a generated part that the settings draw at the
    /// lengths of their chrome metrics.
    pub fn unframed(&self) -> FrameLook {
        FrameLook {
            palette: self.palette,
            size: self.size,
            frame: 1.,
        }
    }

    /// text returns the frame text size whose chrome number at the base size is at_base, such as `text-caption-at-base`: the text
    /// size setting times that number over the chrome number `text-base`.
    pub fn text(&self, at_base: &str) -> Pixels {
        let declared = declarations();
        px(self.size * declared.number(at_base) / declared.number("text-base"))
    }

    /// radius_small returns the radius of a tab and of a control of a card: the radius step r-2 of the scale at the radius of the theme,
    /// as `--r-2` of the page.
    pub fn radius_small(&self) -> Pixels {
        px(scale_step(self.size, f32::from(self.palette.r), "r-2"))
    }
}

/// accessible gives element, the div of a generated part of an element name, the role of the accessibility tree that `Bound` records
/// as role and label as its accessible name, and observes it for the accessibility queries of the tests, as a `Button` of gpui-base
/// sets its role and its label on its div: GPUI reads the accessibility tree from the div and not from `Bound`
/// ([accessibility](../../../docs/spec/host-parity.md#components-from-one-spec)). The reader of the spec takes no other role, so another
/// is the unknown role of the tree.
pub fn accessible(
    element: Stateful<Div>,
    role: &str,
    label: impl Into<SharedString>,
) -> ObservedElement<Stateful<Div>> {
    let role = match role {
        "button" => Role::Button,
        "link" => Role::Link,
        "radio" => Role::RadioButton,
        "radiogroup" => Role::RadioGroup,
        "listbox" => Role::ListBox,
        "list" => Role::List,
        "group" => Role::Group,
        "img" => Role::Image,
        "heading" => Role::Heading,
        "paragraph" => Role::Paragraph,
        "combobox" => Role::ComboBox,
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "status" => Role::Status,
        "separator" => Role::Splitter,
        "row" => Role::Row,
        "tablist" => Role::TabList,
        "tab" => Role::Tab,
        "dialog" => Role::Dialog,
        "textbox" => Role::TextInput,
        _ => Role::Unknown,
    };
    element.test_support().role(role).aria_label(label)
}

/// progressbar gives element, the div of a generated progress bar, the role `ProgressIndicator` with the range 0 to 1 and share as its
/// numeric value, none while the share is not known, and observes it for the accessibility queries of the tests, as `Progress` of
/// gpui-base does on its div ([components from one spec](../../../docs/spec/host-parity.md#components-from-one-spec)).
pub fn progressbar(element: Stateful<Div>, share: Option<f32>) -> ObservedElement<Stateful<Div>> {
    let bar = element
        .test_support()
        .role(Role::ProgressIndicator)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(1.);
    match share {
        Some(share) => bar.aria_numeric_value(f64::from(share)),
        None => bar,
    }
}

/// toggled returns the toggled state of the accessibility tree of a pressed or a checked flag of a generated part.
pub fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

/// kept_lines returns the text of a generated text that keeps its breaks, one paragraph, which holds no blank line: each line without the
/// space at its ends and with one space between words, and no empty line, so a run of newlines is one break
/// ([components from one spec](../../../docs/spec/host-parity.md#components-from-one-spec)).
pub fn kept_lines(text: SharedString) -> SharedString {
    text.split('\n')
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .into()
}

/// path_breaks returns the drawn text of a generated text of a path with a zero-width space after each space, hyphen, slash and
/// backslash, so the line breaks after them ([settings page head](../../../docs/spec/settings.md#page-head)).
pub fn path_breaks(text: SharedString) -> SharedString {
    text.chars()
        .flat_map(|c| {
            if matches!(c, ' ' | '-' | '/' | '\\') {
                vec![c, '\u{200b}']
            } else {
                vec![c]
            }
        })
        .collect::<String>()
        .into()
}

/// SelectState is the state of a generated select between frames ([host parity](../../../docs/spec/host-parity.md)): whether its list is
/// open, the highlighted option, the bounds of its box, under which the list opens, and the focus of its box.
pub struct SelectState {
    pub open: bool,
    pub at: usize,
    pub trigger: Option<gpui_kit::Bounds<Pixels>>,
    pub focus: FocusHandle,
}

/// part_focus returns the one focus of a generated part in look (`docs/spec/cases/part-focus.json`), the values of the focus of a
/// settings field: the ring acc-soft set-focus-ring wide outside the edge, and the edge rail as wide as the line of the theme around the
/// box, drawn over the ring as the page draws its outline over its shadow.
pub fn part_focus(look: &FrameLook) -> Vec<BoxShadow> {
    let p = &look.palette;
    let ring = declarations().length("set-focus-ring");
    [(p.acc_soft, p.bw + ring), (p.rail, p.bw)]
        .into_iter()
        .map(|(color, spread)| BoxShadow {
            color: color.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: spread,
            inset: false,
        })
        .collect()
}

/// edge_ring returns a line of the color color as wide as width around a box, drawn as a shadow, as the page draws
/// `box-shadow: 0 0 0 width color`: the line around the thumb of a generated range.
pub fn edge_ring(color: Rgba, width: Pixels) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: width,
        inset: false,
    }]
}

/// part_focus_handle returns the focus handle of the generated part of the id id, which the window keeps while it draws the part in
/// consecutive frames, so the part holds the keyboard focus from frame to frame; the keys stop at the part while stop holds.
pub fn part_focus_handle(
    id: ElementId,
    stop: bool,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
        .tab_stop(stop)
}

/// reveal_nearest scrolls the scroller of scroll by the least distance that shows the box bounds of an element inside it, its top when
/// the box is higher than the view, as `scrollIntoView({ block: "nearest" })` of the page and ScrollIntoView of mygo do; a box that
/// the view already shows scrolls nothing.
pub fn reveal_nearest(scroll: &gpui_kit::ScrollHandle, bounds: gpui_kit::Bounds<Pixels>) {
    let view = scroll.bounds();
    let mut offset = scroll.offset();
    if bounds.top() < view.top() || bounds.size.height > view.size.height {
        offset.y += view.top() - bounds.top();
    } else if bounds.bottom() > view.bottom() {
        offset.y -= bounds.bottom() - view.bottom();
    } else {
        return;
    }
    scroll.set_offset(offset);
}

/// FrameLook is what the components of the frame chrome draw with: the colors of the applied theme, the text size setting and the
/// frame factor, the common setting textSize, with which every length and text of the frame chrome grows
/// ([rendering](../../../docs/spec/text-size.md#rendering)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameLook {
    pub palette: Palette,
    pub size: f32,
    pub frame: f32,
}

thread_local! {
    /// SCALE_STEPS keeps the steps of the scale for the last text size and radius, so a frame reads a step without computing the scale
    /// again until a token changes.
    static SCALE_STEPS: RefCell<Option<((u32, u32), HashMap<String, f32>)>> = const { RefCell::new(None) };
}

thread_local! {
    /// DRAW_ERRORS holds the errors of the drawing that the shell has not recorded yet, and REPORTED the errors already queued once,
    /// so a miss that every frame repeats is recorded once.
    static DRAW_ERRORS: RefCell<(Vec<String>, HashSet<String>)> = RefCell::new((Vec::new(), HashSet::new()));
}

/// draw_error queues the error text of a drawing that falls back instead of stopping the frame, once per text.
pub fn draw_error(text: String) {
    DRAW_ERRORS.with(|errors| {
        let (queued, reported) = &mut *errors.borrow_mut();
        if reported.insert(text.clone()) {
            queued.push(text);
        }
    });
}

/// fell_back queues the error text of a read of runtime data (state, a reply of the host, a spec, plugin input, the window) that the
/// drawing cannot use, once, and returns the neutral fallback, so the frame goes on.
pub fn fell_back<T>(text: String, fallback: T) -> T {
    draw_error(text);
    fallback
}

/// choice_or is value when it is one of values, the values of the choice param of the component component; any other value queues the
/// error of the drawing once and is fallback, the default of the choice, so a wrong value of a plugin tree costs no frame (F1987-38.45).
pub(crate) fn choice_or(
    component: &str,
    param: &str,
    value: SharedString,
    fallback: &'static str,
    values: &[&str],
) -> SharedString {
    if values.contains(&value.as_ref()) {
        return value;
    }
    draw_error(format!("{component} {param} {value} is not one of {}", values.join(", ")));
    SharedString::new_static(fallback)
}

/// take_draw_errors returns the queued errors of the drawing and empties the queue.
pub fn take_draw_errors() -> Vec<String> {
    DRAW_ERRORS.with(|errors| std::mem::take(&mut errors.borrow_mut().0))
}

/// scale_step returns the step name of the scale at the text size size and the radius radius. A name that the scale does not hold
/// is a defect of the build, which draws 0 and queues its error once instead of stopping the frame.
pub(crate) fn scale_step(size: f32, radius: f32, name: &str) -> f32 {
    SCALE_STEPS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (size.to_bits(), radius.to_bits());
        if cache.as_ref().map(|(at, _)| *at) != Some(key) {
            *cache = Some((key, declarations().scale_steps(size, radius)));
        }
        match cache.as_ref().and_then(|(_, steps)| steps.get(name)) {
            Some(step) => *step,
            // A step that the scale does not hold draws 0 and queues its error once.
            None => {
                draw_error(format!("the scale has no step {name}"));
                0.
            }
        }
    })
}

impl FrameLook {
    /// unframed returns this look at the frame factor 1: a part without the frame draws each step at no frame factor, whatever look
    /// its caller passes ([structure fields](../../../docs/spec/host-parity.md#structure-fields)).
    pub fn unframed(&self) -> FrameLook {
        FrameLook { frame: 1., ..*self }
    }

    /// step returns the length name of the scale ([the scale](../../../docs/spec/host-parity.md#the-scale)) at the text size and the
    /// radius of the theme, times the frame factor, by which every length of the frame chrome grows (length).
    pub fn step(&self, name: &str) -> Pixels {
        px(scale_step(self.size, f32::from(self.palette.r), name) * self.frame)
    }

    /// look returns the look of the palette at the text size times the frame factor, the look of the tooltip of a component of the frame
    /// look.
    pub fn look(&self) -> Look {
        Look {
            palette: self.palette,
            size: self.size * self.frame,
        }
    }

    /// mix returns `color-mix(in srgb, color, base)` at the percent of the mix step name of the scale, as the page draws a color of a mix
    /// step.
    pub fn mix(&self, color: Rgba, name: &str, base: Rgba) -> Rgba {
        mix(
            color,
            scale_step(self.size, f32::from(self.palette.r), name) / 100.,
            base,
        )
    }

    /// alpha returns color at the opacity of the alpha step name of the scale, as the page draws a color of an alpha step.
    pub fn alpha(&self, color: Rgba, name: &str) -> Rgba {
        mix(
            color,
            scale_step(self.size, f32::from(self.palette.r), name),
            transparent(),
        )
    }

    /// opacity returns the opacity name: an alpha step of the scale, such as `alpha-5`, or a chrome opacity token, such as
    /// `set-disabled-opacity` of a disabled control ([controls](../../../docs/spec/settings.md#controls)). A name that is
    /// neither draws opaque and queues its error once, which the shell records, so a missing token never stops the frame.
    pub fn opacity(&self, name: &str) -> f32 {
        // An alpha step reads the cached steps of the scale without the panic of scale_step on a miss.
        let step = name
            .starts_with("alpha-")
            .then(|| {
                let key = (self.size.to_bits(), f32::from(self.palette.r).to_bits());
                SCALE_STEPS.with(|cache| {
                    let mut cache = cache.borrow_mut();
                    if cache.as_ref().map(|(at, _)| *at) != Some(key) {
                        *cache = Some((
                            key,
                            declarations().scale_steps(self.size, f32::from(self.palette.r)),
                        ));
                    }
                    cache
                        .as_ref()
                        .and_then(|(_, steps)| steps.get(name).copied())
                })
            })
            .flatten();
        match step.or_else(|| declarations().chrome_number(name)) {
            Some(opacity) => opacity,
            None => {
                draw_error(format!(
                    "the opacity {name} is no alpha step of the scale and no chrome number"
                ));
                1.
            }
        }
    }

    /// ratio returns the named ratio name of the scale, such as `ratio-activity-icon`, without the frame factor: the length that it
    /// scales has the factor already.
    pub fn ratio(&self, name: &str) -> f32 {
        scale_step(self.size, f32::from(self.palette.r), name)
    }

    /// weight returns the weight name of the scale, such as `weight-strong`.
    pub fn weight(&self, name: &str) -> FontWeight {
        FontWeight(scale_step(self.size, f32::from(self.palette.r), name))
    }

    /// length returns the chrome length name at the frame factor.
    pub fn length(&self, name: &str) -> Pixels {
        declarations().length(name) * self.frame
    }

    /// text returns the size of a frame text whose chrome number at the base size is at_base, at the frame factor.
    pub fn text(&self, at_base: &str) -> Pixels {
        let declared = declarations();
        px(self.size * declared.number(at_base) / declared.number("text-base") * self.frame)
    }

    /// line returns the height of a line of a text of size text: the whole points of the text size times the chrome number
    /// line-height, as a line box of WebKit is.
    pub fn line(&self, text: Pixels) -> Pixels {
        px((f32::from(text) * declarations().number("line-height") + 1e-3).floor())
    }

    /// line_of returns the line of a text of the size text whose chrome number is name, as the size times that number, rounded down.
    pub fn line_of(&self, text: Pixels, name: &str) -> Pixels {
        px((f32::from(text) * declarations().number(name) + 1e-3).floor())
    }

    /// line_up returns the line of a text of the size text whose chrome number is name, rounded up to whole points.
    pub fn line_up(&self, text: Pixels, name: &str) -> Pixels {
        px((f32::from(text) * declarations().number(name)).ceil())
    }

    /// radius_small returns the radius of a tab and of a control of the chrome: the radius step r-2 of the scale at the radius of the
    /// theme, as `--r-2` of the page.
    pub fn radius_small(&self) -> Pixels {
        px(scale_step(self.size, f32::from(self.palette.r), "r-2"))
    }
    /// radius_ratio returns the radius of the theme at the chrome ratio name, rounded to whole points, as the page rounds
    /// `calc(var(--r) * ratio)` to the pixel: the radius of a row of the look radius `{ratio}`, as `r-sm-ratio` gives the card of a
    /// dialog its radius.
    pub fn radius_ratio(&self, name: &str) -> Pixels {
        px((f32::from(self.palette.r) * declarations().number(name)).round())
    }
}

/// MotionOverrides holds the reduced motion override of each window that the `motion` event of `diagnostics.motion` set
/// ([diagnostic builds](../../../docs/spec/endpoint.md#diagnostic-builds)); a window without one reads the platform value.
#[derive(Default)]
struct MotionOverrides(HashMap<WindowId, bool>);

impl Global for MotionOverrides {}

/// reduce_motion returns whether the window draws no motion: the override of the window when the host set one, else the platform value
/// that `gpui_base` reads into [App::reduce_motion] at the start of the application. The turning mark and the remaining-time bar of a
/// toast read it ([components from one spec](../../../docs/spec/host-parity.md#components-from-one-spec)).
pub fn reduce_motion(window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    cx.try_global::<MotionOverrides>()
        .and_then(|overrides| overrides.0.get(&id).copied())
        // default: a window without its own motion override follows the application.
        .unwrap_or_else(|| cx.reduce_motion())
}

/// set_reduce_motion records the override of the `motion` event `{reduce}` for the window, a boolean, or null for the platform value, and
/// draws the window again.
pub fn set_reduce_motion(window: &mut Window, payload: &Value, cx: &mut App) {
    let id = window.window_handle().window_id();
    let overrides = &mut cx.default_global::<MotionOverrides>().0;
    match payload["reduce"].as_bool() {
        Some(reduce) => {
            overrides.insert(id, reduce);
        }
        None => {
            overrides.remove(&id);
        }
    }
    window.refresh();
}

/// natural_size restores the natural size of a row that leaves with no width and no height at rest (the generated reveal of a leaving
/// row): both sides of the refinement take Length::Auto, so the row is laid out at the size of its content under the hover of its group.
pub fn natural_size(mut style: gpui_kit::StyleRefinement) -> gpui_kit::StyleRefinement {
    style.size.width = Some(gpui_kit::Length::Auto);
    style.size.height = Some(gpui_kit::Length::Auto);
    style
}

/// hovered returns whether the pointer stood on the element id in the last frame and the listener that keeps it: a component whose
/// children change with the hover, such as the color of an icon, reads it while it draws.
pub fn hovered(
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> (
    bool,
    impl Fn(&bool, &mut Window, &mut App) + Clone + 'static,
) {
    let state = window.use_keyed_state(id, cx, |_, _| false);
    let now = *state.read(cx);
    let listener = move |hovered: &bool, _: &mut Window, cx: &mut App| {
        state.update(cx, |state, cx| {
            if *state != *hovered {
                *state = *hovered;
                cx.notify();
            }
        })
    };
    (now, listener)
}

/// Tooltip is the tooltip of an element, the `title` of the page workbench, which the web view draws as the tooltip of the platform
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the popup `gpui_base::Tooltip`, which gives the role
/// `tooltip`, around TooltipFrame of the spec, the frame of the popover of the design around its text (F1987-70.10). An element takes it
/// through [Tipped], so GPUI shows it at the pointer after its delay and hides it on a leave, a press, a scroll and a key press.
pub struct Tooltip {
    text: SharedString,
    look: Look,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        TooltipBase::new("tooltip").child(crate::components_chrome::TooltipFrame::new(
            self.text.clone(),
            self.look.unframed(),
        ))
    }
}

/// Tipped gives an element the [Tooltip] of a text through the tooltip of a GPUI element, which shows it 500 ms after the pointer
/// rests on the element, one point right of and below the pointer, and hides it on a leave, a press, a scroll and a key press, as the
/// platform tooltip of a `title` behaves.
pub trait Tipped: StatefulInteractiveElement + Sized {
    /// tipped gives the element the tooltip text in the look look.
    fn tipped(self, text: impl Into<SharedString>, look: Look) -> Self {
        let text = text.into();
        self.tooltip(move |_, cx| {
            let text = text.clone();
            cx.new(|_| Tooltip { text, look }).into()
        })
    }
}

impl<E: StatefulInteractiveElement> Tipped for E {}

thread_local! {
    /// The font families that the text system of the application of this thread holds, which [read_font_families] reads.
    static FONT_FAMILIES: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
}

/// read_font_families reads the font families that the text system of cx holds, from which [StackFont::stack_font] chooses the family
/// of a font stack on this thread. The shell of a window reads them on the thread of the window when it makes the window, before a
/// component draws, because a component builds its elements without the application.
pub fn read_font_families(cx: &App) {
    let families = cx.text_system().all_font_names().into_iter().collect();
    FONT_FAMILIES.with(|held| *held.borrow_mut() = Some(families));
}

/// FontStack is a font stack of `workbench.json`, a CSS font-family list, read as the families that GPUI resolves.
///
/// GPUI takes one family name and a list of fallback families (`Font.fallbacks`). The text system of gpui-pre 0.3.15 resolves the
/// family by its exact name and, when no face of that name exists, draws with its own fallback stack and leaves `Font.fallbacks`
/// unread (`resolve_font_uncached` of `text_system.rs`); `Font.fallbacks` only give the faces for the characters that the family has
/// no glyph for (`load_family` of `cosmic_text_system.rs`, `apply_features_and_fallbacks` of the Core Text system and the font
/// fallbacks of DirectWrite). A stack therefore takes as its family the first of its families that the text system holds, and the
/// held families after it as the fallbacks, which is the family that CSS takes for each character of the stack.
///
/// GPUI resolves no CSS generic family. A generic family takes the family that `genericFonts` of `workbench.json` names for it on the
/// platform of the build, the family that WebKit draws for it there (on macOS `ui-monospace` the system mono font
/// `.AppleSystemUIFontMonospaced`, `monospace` Courier). Where the table names none, `monospace` and `ui-monospace` take the mono
/// family of the default typography of gpui-base (`TypographyTokens`), which it names for each platform (Menlo, Consolas or DejaVu
/// Sans Mono), and `sans-serif`, `ui-sans-serif`, `system-ui` and the names of the system font of WebKit and Blink (`-apple-system`,
/// `BlinkMacSystemFont`) its sans family `.SystemUIFont`, which the text system of each platform resolves itself to the system UI
/// font (`font_name_with_fallbacks` of `text_system.rs`, `.SystemUIFont` of `direct_write.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct FontStack {
    families: Vec<SharedString>,
    /// systems are the families of the stack that `genericFonts` names for a system font generic family (`system-ui`, its aliases
    /// and `ui-*`), whose system cascade covers every character, so the families after them in the stack draw none, as in WebKit.
    systems: Vec<SharedString>,
}

impl FontStack {
    /// read reads the CSS font-family list stack: each family in its order, a generic family as the family that GPUI resolves for
    /// it, and each family once. A list that CSS does not parse, a list without a family and a generic family that GPUI does not
    /// resolve, such as `serif`, are refused.
    pub fn read(stack: &str) -> Result<Self, String> {
        let parsed = svgtypes::parse_font_families(stack).map_err(|error| {
            format!("the font stack {stack:?} is no CSS font-family list: {error}")
        })?;
        let typography = TypographyTokens::default();
        let mut families: Vec<SharedString> = Vec::new();
        let mut systems: Vec<SharedString> = Vec::new();
        for family in parsed {
            let (generic, named) = match &family {
                FontFamily::Named(name) => match name.as_str() {
                    "ui-monospace" | "ui-sans-serif" | "system-ui" | "-apple-system"
                    | "BlinkMacSystemFont" | "ui-serif" | "ui-rounded" => (Some(name.clone()), None),
                    _ => (None, Some(name.clone())),
                },
                generic => (Some(generic.to_string()), None),
            };
            let name = match generic {
                // default: the match above gives a named family whenever it gives no generic family.
                None => SharedString::from(named.unwrap_or_default()),
                Some(generic) => match declarations().generic_font(&generic) {
                    Some(declared) => {
                        let declared = SharedString::from(declared.to_string());
                        if is_system_generic(&generic) && !systems.contains(&declared) {
                            systems.push(declared.clone());
                        }
                        declared
                    }
                    None => match generic.as_str() {
                        "monospace" | "ui-monospace" => typography.mono.clone(),
                        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system"
                        | "BlinkMacSystemFont" => typography.sans.clone(),
                        _ => return Err(unresolved(stack, &generic)),
                    },
                },
            };
            if !families.contains(&name) {
                families.push(name);
            }
        }
        if families.is_empty() {
            return Err(format!("the font stack {stack:?} names no family"));
        }
        Ok(Self { families, systems })
    }

    /// declared reads the font stack stack of `workbench.json`; a stack that [FontStack::read] refuses is an error of the declaration,
    /// which falls back to system-ui.
    pub fn declared(stack: &str) -> Self {
        // A stack that names no family draws the generic system-ui and queues its error once.
        // default: draw_error reports the refused stack once, and the stack draws system-ui.
        Self::read(stack).unwrap_or_else(|error| {
            draw_error(format!("workbench.json: {error}"));
            // invariant: system-ui is a generic family that read takes.
            Self::read("system-ui").expect("system-ui is a generic family")
        })
    }

    /// families returns the families of the stack in their order.
    pub fn families(&self) -> &[SharedString] {
        &self.families
    }

    /// choose returns the family and the fallbacks of the stack over the families held: the first family that the text system
    /// holds, with the sans family of gpui-base and the families that `genericFonts` names for the platform held always (the text
    /// system lists no system family whose name starts with a dot), and the held families after it; a system font of `genericFonts`
    /// takes no fallbacks, because its system cascade draws every character, as WebKit draws `ui-monospace,D2Coding` as
    /// `ui-monospace` alone. A stack without a held family takes its
    /// first family, which GPUI replaces with its own fallback stack and logs.
    pub fn choose(&self, held: &HashSet<String>) -> (SharedString, FontFallbacks) {
        let sans = TypographyTokens::default().sans;
        let is_held = |family: &SharedString| {
            *family == sans
                || held.contains(family.as_ref())
                || declarations().is_generic_font(family)
        };
        let Some(at) = self.families.iter().position(is_held) else {
            return (self.families[0].clone(), FontFallbacks::default());
        };
        if self.systems.contains(&self.families[at]) {
            return (self.families[at].clone(), FontFallbacks::default());
        }
        let fallbacks = self.families[at + 1..]
            .iter()
            .filter(|family| is_held(family))
            .map(SharedString::to_string)
            .collect();
        (
            self.families[at].clone(),
            FontFallbacks::from_fonts(fallbacks),
        )
    }
}

/// ui_font returns the UI font of the declaration (`ui-font`), in which the settings tab draws its text whatever the font setting is,
/// as the settings of the page workbench draw them in `--ui-font`.
pub fn ui_font() -> FontStack {
    FontStack::declared(declarations().token("ui-font"))
}

/// mono_font returns the UI mono font of the declaration (`ui-mono-font`), in which the controls and the settings draw the values of
/// code, as the settings of the page workbench draw them in `--ui-mono-font`.
pub fn mono_font() -> FontStack {
    FontStack::declared(declarations().token("ui-mono-font"))
}

/// is_system_generic reports whether generic names the system font of CSS Fonts 4 (`system-ui`, its WebKit and Blink aliases and the
/// `ui-*` families), whose system cascade WebKit and mygo use for every character (`systemCascade` of the Core Text system of mygo).
fn is_system_generic(generic: &str) -> bool {
    matches!(
        generic,
        "system-ui" | "-apple-system" | "BlinkMacSystemFont" | "ui-monospace" | "ui-sans-serif" | "ui-serif" | "ui-rounded"
    )
}

/// unresolved returns the error of the stack stack that names the generic family generic, which neither `genericFonts` for the
/// platform nor GPUI resolves.
fn unresolved(stack: &str, generic: &str) -> String {
    format!(
        "the font stack {stack:?} names the generic family {generic}, which neither genericFonts for this platform nor GPUI resolves"
    )
}

/// Drawn is an element that a page drew through the components of the set and holds until it places it, such as the drawn tree of a
/// spec surface that a seat takes: the page holds it as an item, without the methods that lay out or paint an element (F1987-37.41).
pub struct Drawn(gpui_kit::AnyElement);

impl Drawn {
    /// of returns part as a drawn item.
    pub fn of(part: impl IntoElement) -> Self {
        Self(part.into_any_element())
    }
}

impl IntoElement for Drawn {
    type Element = gpui_kit::AnyElement;

    fn into_element(self) -> gpui_kit::AnyElement {
        self.0
    }
}

/// fill returns the box that fills its parent with items, one over the other in their order, as the parts of the top layer and the
/// nodes of a spec surface stand in the room of their holder.
pub fn fill<E: IntoElement>(items: impl IntoIterator<Item = E>) -> impl IntoElement {
    div().size_full().children(items)
}

/// nothing returns an element that draws nothing, as the top layer draws before the host opened it.
pub fn nothing() -> impl IntoElement {
    div()
}

/// Parts adds the items of a list to a component of the set as its next children, as part adds one item: a page composes a component
/// of many items through it, because a page names no trait of GPUI that adds a child to an element (F1987-37.12).
pub trait Parts: ParentElement + Sized {
    /// parts adds each of parts, in its order, as the next child.
    fn parts<E: IntoElement>(mut self, parts: impl IntoIterator<Item = E>) -> Self {
        self.extend(parts.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl<T: ParentElement> Parts for T {}

/// held_font returns the family and the fallbacks that stack takes over the font families of the text system of this thread, as
/// [StackFont::stack_font] sets them, so a measure of a text lays it out in the font that the element draws.
pub fn held_font(stack: &FontStack) -> (SharedString, FontFallbacks) {
    FONT_FAMILIES.with(|held| match &*held.borrow() {
        Some(held) => stack.choose(held),
        // invariant: the shell of a window reads the families on the thread of the window before a component draws, as stack_font
        // requires.
        None => panic!(
            "the font families of the text system were not read on this thread: read_font_families runs before a component draws"
        ),
    })
}

/// StackFont gives an element the family and the fallbacks of a font stack.
pub trait StackFont: Styled + Sized {
    /// stack_font sets the family and the fallbacks that stack takes over the font families of the text system of this thread
    /// ([read_font_families]) as the font of the element and its children; the weight and the style stay as the element sets them.
    fn stack_font(mut self, stack: &FontStack) -> Self {
        let (family, fallbacks) = FONT_FAMILIES.with(|held| match &*held.borrow() {
            Some(held) => stack.choose(held),
            // invariant: the shell of a window reads the families on the thread of the window before a component draws, so no runtime
            // data reaches this arm; a component that draws before that read stops with the error
            // ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)).
            None => panic!(
                "the font families of the text system were not read on this thread: read_font_families runs before a component draws"
            ),
        });
        let style = self.text_style();
        style.font_family = Some(family);
        style.font_fallbacks = Some(fallbacks);
        self
    }
}

impl<E: Styled> StackFont for E {}

/// stack_run returns a text run of len bytes in the text style of window with the family and the fallbacks of stack that stack_font
/// gives an element, so a width measured with it is the width that an element of stack_font draws (#F2181).
pub fn stack_run(stack: &FontStack, window: &Window, len: usize) -> gpui_kit::TextRun {
    let (family, fallbacks) = FONT_FAMILIES.with(|held| match &*held.borrow() {
        Some(held) => stack.choose(held),
        // invariant: the shell of a window reads the families on the thread of the window before a component draws, as for stack_font.
        None => panic!(
            "the font families of the text system were not read on this thread: read_font_families runs before a component draws"
        ),
    });
    let mut style = window.text_style();
    style.font_family = family;
    style.font_fallbacks = Some(fallbacks);
    style.to_run(len)
}

/// Step is the hook of a spin button that the keys Up and Down run with the direction of the step: a generated field of the role
/// spinbutton runs it through the NumberInput of gpui-base, whose key context binds the two keys
/// ([host parity](../../../docs/spec/host-parity.md#components-from-one-spec)).
/// It is a type of the component set, so the component file exports no alias of a GPUI type.
#[derive(Clone)]
pub struct Step(std::rc::Rc<dyn Fn(gpui_kit::base::StepAction, &mut Window, &mut App)>);

impl Step {
    /// new returns the hook that runs step with the direction of the step.
    pub fn new(step: impl Fn(gpui_kit::base::StepAction, &mut Window, &mut App) + 'static) -> Self {
        Self(std::rc::Rc::new(step))
    }

    /// run runs the hook with the direction action of the step.
    pub fn run(&self, action: gpui_kit::base::StepAction, window: &mut Window, cx: &mut App) {
        (self.0)(action, window, cx)
    }
}

/// transparent returns the color `transparent` of CSS.
pub fn transparent() -> Rgba {
    Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    }
}

/// mix returns `color-mix(in srgb, a share, b)` of CSS Color 5: each channel mixed with premultiplied alpha, so a mix with
/// `transparent` keeps the color of a at share of its opacity.
pub fn mix(a: Rgba, share: f32, b: Rgba) -> Rgba {
    let alpha = a.a * share + b.a * (1. - share);
    if alpha == 0. {
        return transparent();
    }
    let channel = |x: f32, y: f32| (x * a.a * share + y * b.a * (1. - share)) / alpha;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha,
    }
}

/// accent_foreground returns the text color on the accent accent: the chrome color acc-fg-on-light when the WCAG relative luminance
/// of the accent is above the chrome number acc-fg-threshold, else acc-fg-on-dark ([controls](../../../docs/spec/settings.md#controls)).
pub fn accent_foreground(accent: Rgba) -> Rgba {
    gpui_kit::rgba(declarations().rgba(accent_foreground_name(accent)))
}

/// accent_foreground_hex returns the chrome color of the text on the accent of the hexadecimal RGBA accent, as accent_foreground_text.
pub fn accent_foreground_hex(accent: u32) -> &'static str {
    accent_foreground_text(gpui_kit::rgba(accent))
}

/// apply_system_reduce_motion reads the platform value of the reduced motion into the app, which gpui-base follows.
pub fn apply_system_reduce_motion(cx: &mut App) {
    gpui_kit::base::apply_system_reduce_motion(cx);
}

/// accent_foreground_text returns the text of the chrome color of the text on the accent accent, as `workbench.json` writes it: the
/// value of the theme token `--acc-fg` that the page workbench sends ([theme tokens](../../../docs/spec/settings.md#theme-tokens)).
pub fn accent_foreground_text(accent: Rgba) -> &'static str {
    declarations().token(accent_foreground_name(accent))
}

/// accent_foreground_name returns the name of the chrome color of the text on the accent accent: acc-fg-on-light when the WCAG
/// relative luminance of the accent is above the chrome number acc-fg-threshold, else acc-fg-on-dark.
fn accent_foreground_name(accent: Rgba) -> &'static str {
    let linear = |channel: f32| {
        // The channel in eight bits, as the page workbench reads it from the hexadecimal notation.
        let channel = (channel * 255.).round() / 255.;
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(accent.r) + 0.7152 * linear(accent.g) + 0.0722 * linear(accent.b);
    if luminance > declarations().number("acc-fg-threshold") {
        "acc-fg-on-light"
    } else {
        "acc-fg-on-dark"
    }
}

/// icon_document returns the SVG document of the declared icon name in the box and the shape of its declaration, its lines at the
/// stroke width stroke of `iconStrokes` that the place that draws it names (F1987-6.9).
pub fn icon_document(name: &str, stroke: &str) -> String {
    document(name, stroke, declarations().icon(name))
}

/// head_icon_document returns the SVG document of the declared icon name as a button of a card head draws it, the `.chrome__act` and
/// `.chrome__more` of the page workbench: [icon_document] with the `.half` part of a split icon filled in the current color without a
/// stroke at the opacity `card-act-half-opacity`.
pub fn head_icon_document(name: &str, stroke: &str) -> String {
    let declared = declarations();
    let half = format!(
        r#"fill="currentColor" stroke="none" opacity="{}""#,
        declared.number("card-act-half-opacity")
    );
    document(
        name,
        stroke,
        &declared.icon(name).replace(r#"class="half""#, &half),
    )
}

/// document returns the SVG document of the elements elements of the declared icon name: as large as the box of the declaration, and
/// painted by its shape, lines in the current color at the stroke width stroke of `iconStrokes`, a figure filled in the current color,
/// or an image of its own colors, for which stroke names nothing.
fn document(name: &str, stroke: &str, elements: &str) -> String {
    let declared = declarations();
    let icon = declared.declared_icon(name);
    let paint = match icon.shape {
        "stroke" => format!(
            r#" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round""#,
            declared.icon_stroke(stroke)
        ),
        "fill" => r#" fill="currentColor" stroke="none""#.to_string(),
        _ => String::new(),
    };
    let (width, height) = box_size(icon.view_box);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{}"{paint}>{elements}</svg>"#,
        icon.view_box
    )
}

/// box_size returns the width and the height of a view box of four numbers, which the reader of the declaration has checked.
fn box_size(view_box: &str) -> (&str, &str) {
    match view_box.split(' ').collect::<Vec<_>>()[..] {
        [_, _, width, height] => (width, height),
        _ => fell_back(
            format!("the view box {view_box:?} is not four numbers"),
            ("16", "16"),
        ),
    }
}

/// logo_svg returns the SVG document of the brand logo in the mode mode: the declared icon brand-logo in its box, an image, with the
/// brand text color of the mode (brand-text-dark or brand-text-light) for the current color.
pub fn logo_svg(mode: &str) -> String {
    let declared = declarations();
    document(
        "brand-logo",
        "",
        &declared.icon("brand-logo").replace(
            "currentColor",
            declared.token(&format!("brand-text-{mode}")),
        ),
    )
}

/// image_svg returns the SVG document of the declared icon name of the shape `image`, an image of its own colors in its box, with the
/// chrome color color for the current color. An icon of another shape, or a name that the declaration does not hold, is refused.
pub fn image_svg(name: &str, color: &str) -> Result<String, String> {
    let declared = declarations();
    image_shape(name)?;
    if !declared.has_token(color) {
        return Err(format!("workbench.json declares no chrome color {color}"));
    }
    Ok(document(
        name,
        "",
        &declared
            .icon(name)
            .replace("currentColor", declared.token(color)),
    ))
}

/// image_shape returns the width over the height of the box of the declared icon name of the shape `image`; an icon that the
/// declaration does not hold, of another shape or of a box of no positive height is refused.
pub fn image_shape(name: &str) -> Result<f32, String> {
    let declared = declarations();
    if !declared.has_icon(name) {
        return Err(format!("workbench.json declares no icon {name}"));
    }
    let icon = declared.declared_icon(name);
    if icon.shape != "image" {
        return Err(format!("the icon {name} is no image but {}", icon.shape));
    }
    let (wide, high) = box_size(icon.view_box);
    match (wide.parse::<f32>(), high.parse::<f32>()) {
        (Ok(wide), Ok(high)) if high > 0. => Ok(wide / high),
        _ => Err(format!(
            "the box of the icon {name} is {wide} by {high}, not a width over a height"
        )),
    }
}

/// logo_shape returns the width over the height of the box of the declared icon brand-logo.
pub fn logo_shape() -> f32 {
    let (wide, high) = box_size(declarations().declared_icon("brand-logo").view_box);
    match (wide.parse::<f32>(), high.parse::<f32>()) {
        (Ok(wide), Ok(high)) if high > 0. => wide / high,
        _ => fell_back(
            format!(
                "the box of the icon brand-logo is {wide} by {high}, not a width over a height"
            ),
            1.,
        ),
    }
}

/// DeclaredIcons is the asset source of the declared icons: the path `icons/<name>.svg` gives the SVG document of the icon name at
/// the named stroke `design` of the design icons, `icons/<stroke>/<name>.svg` the icon at the named stroke stroke of `iconStrokes`,
/// `icons/head/<stroke>/<name>.svg` the icon of a card head button ([head_icon_document]), each in the box and the shape of its
/// declaration,
/// `logo/<mode>.svg` the brand logo of the mode, a [plane_map] path the map of the cards of a plane, and a [plugin_icon] path the
/// icon of a plugin. The application installs it,
/// so an [Icon], a [Logo] and the heading of a group of the picker find their documents.
pub struct DeclaredIcons;

/// The prefix of the asset path of the brand logo, which [DeclaredIcons] serves.
const LOGO_PATH: &str = "logo/";

/// The asset path of an image icon in a chrome color, `image/<color>/<name>.svg`, which [image_svg] gives (F1987-6.24).
const IMAGE_PATH: &str = "image/";

/// The segment of the asset path of a card head icon after `icons/`.
const HEAD_PATH: &str = "head";

/// The named stroke of a design icon (designIcon of the page workbench).
const DESIGN_STROKE: &str = "design";

impl AssetSource for DeclaredIcons {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if let Some(mode) = path
            .strip_prefix(LOGO_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        {
            if mode != "dark" && mode != "light" {
                return Err(
                    std::io::Error::other(format!("{path}: the logo has no mode {mode}")).into(),
                );
            }
            return Ok(Some(Cow::Owned(logo_svg(mode).into_bytes())));
        }
        if let Some(file) = path
            .strip_prefix(IMAGE_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        {
            let Some((color, name)) = file.split_once('/') else {
                return Err(std::io::Error::other(format!(
                    "{path} is no image path image/<color>/<name>.svg"
                ))
                .into());
            };
            let svg = image_svg(name, color).map_err(std::io::Error::other)?;
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        if let Some(map) = path
            .strip_prefix(MAP_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        {
            let svg = map_svg(map).map_err(std::io::Error::other)?;
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        if let Some(icon) = path
            .strip_prefix(PLUGIN_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        {
            let svg = plugin_icon_svg(icon).map_err(std::io::Error::other)?;
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        let Some(file) = path
            .strip_prefix(ICON_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        else {
            return Ok(None);
        };
        let (head, stroke, name) = match file.split('/').collect::<Vec<_>>()[..] {
            [name] => (false, DESIGN_STROKE, name),
            [HEAD_PATH, stroke, name] => (true, stroke, name),
            [stroke, name] => (false, stroke, name),
            _ => {
                return Err(std::io::Error::other(format!(
                    "{path} is no icon path icons/<name>.svg, icons/<stroke>/<name>.svg or icons/head/<stroke>/<name>.svg"
                ))
                .into());
            }
        };
        let declared = declarations();
        if !declared.has_icon_stroke(stroke) {
            return Err(std::io::Error::other(format!(
                "{path}: workbench.json declares no icon stroke {stroke}"
            ))
            .into());
        }
        if !declared.has_icon(name) {
            return Err(
                std::io::Error::other(format!("workbench.json declares no icon {name}")).into(),
            );
        }
        let document = if head {
            head_icon_document(name, stroke)
        } else {
            icon_document(name, stroke)
        };
        Ok(Some(Cow::Owned(document.into_bytes())))
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        if !ICON_PATH.starts_with(path) && !path.starts_with(ICON_PATH) {
            return Ok(Vec::new());
        }
        Ok(declarations()
            .icon_names()
            .map(|name| format!("{ICON_PATH}{name}.svg").into())
            .collect())
    }
}

/// drawn_icon returns the asset path of the declared icon name at the named stroke stroke of `iconStrokes`, which [DeclaredIcons]
/// serves.
pub fn drawn_icon(name: &str, stroke: &str) -> String {
    declarations().icon_stroke(stroke);
    format!("{ICON_PATH}{stroke}/{name}.svg")
}

/// Icon is a declared icon in a square of the side size. It draws no color of its own: its caller, a generated block of the spec, gives
/// it the color of its look through [Styled], as `text_color`, which the svg of the icon paints (F1987-70.10).
#[derive(IntoElement, Clone, Debug, PartialEq)]
pub struct Icon {
    name: SharedString,
    size: Pixels,
    path: SharedString,
    style: gpui_kit::StyleRefinement,
    hover: Option<(SharedString, gpui_kit::StyleRefinement)>,
    turn: f32,
}

impl Icon {
    /// new returns the declared icon name. The name must be an icon of `workbench.json`.
    pub fn new(name: impl Into<SharedString>, size: Pixels) -> Self {
        let name = name.into();
        declarations().icon(&name);
        Self {
            path: format!("{ICON_PATH}{name}.svg").into(),
            name,
            size,
            style: gpui_kit::StyleRefinement::default(),
            hover: None,
            turn: 0.,
        }
    }

    /// turned turns the icon by degrees around its center while on is set, as the chevron of a fold head turns while its box shows
    /// ([components from one spec](../../../docs/spec/host-parity.md#components-from-one-spec)).
    pub fn turned(mut self, on: bool, degrees: f32) -> Self {
        self.turn = if on { degrees } else { 0. };
        self
    }

    /// group_hover gives the icon the style that style refines while the pointer is over the element of the group group, as the hover
    /// of a part colors its label; the caller writes that style from its look.
    pub fn group_hover(
        mut self,
        group: impl Into<SharedString>,
        style: impl FnOnce(gpui_kit::StyleRefinement) -> gpui_kit::StyleRefinement,
    ) -> Self {
        self.hover = Some((group.into(), style(gpui_kit::StyleRefinement::default())));
        self
    }

    /// drawn draws the icon at the named stroke stroke of `iconStrokes` in place of the stroke of the design icons.
    pub fn drawn(mut self, stroke: &str) -> Self {
        self.path = drawn_icon(&self.name, stroke).into();
        self
    }

    /// head draws the icon as a card head button draws a tool, at the named stroke stroke of `iconStrokes` and with the half of a split
    /// icon filled ([head_icon_document]); a filled icon, as the tool menu `card-more`, is filled by its shape.
    pub fn head(mut self, stroke: &str) -> Self {
        declarations().icon_stroke(stroke);
        self.path = format!("{ICON_PATH}{HEAD_PATH}/{stroke}/{}.svg", self.name).into();
        self
    }

    /// path returns the asset path of the document of the icon, which [DeclaredIcons] serves.
    pub fn path(&self) -> SharedString {
        self.path.clone()
    }
}

impl Styled for Icon {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut icon = svg().path(self.path).flex_none().size(self.size);
        gpui_kit::Refineable::refine(icon.style(), &self.style);
        icon.when_some(self.hover, |icon, (group, hover)| {
            icon.group_hover(group, move |_| hover)
        })
        .when(self.turn != 0., |icon| {
            icon.with_transformation(Transformation::rotate(radians(self.turn.to_radians())))
        })
    }
}

/// ImageIcon is a declared icon of the shape `image`, an image of its own colors, height high with the proportions of its declared
/// box, with the chrome color color for its current color (F1987-6.24).
#[derive(IntoElement)]
pub struct ImageIcon {
    name: SharedString,
    color: SharedString,
    height: Pixels,
    shape: f32,
}

impl ImageIcon {
    /// new returns the image icon name in the chrome color color, height high; an icon that [image_shape] refuses or a color that the
    /// declaration does not hold is refused, so the caller reports it.
    pub fn new(
        name: impl Into<SharedString>,
        color: impl Into<SharedString>,
        height: Pixels,
    ) -> Result<Self, String> {
        let (name, color) = (name.into(), color.into());
        let shape = image_shape(&name)?;
        if !declarations().has_token(&color) {
            return Err(format!("workbench.json declares no chrome color {color}"));
        }
        Ok(Self {
            name,
            color,
            height,
            shape,
        })
    }
}

impl RenderOnce for ImageIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The icon has colors of its own, so it is an image: an svg element draws one color, its text color.
        img(SharedString::from(format!(
            "{IMAGE_PATH}{}/{}.svg",
            self.color, self.name
        )))
        .flex_none()
        .h(self.height)
        .w(self.height * self.shape)
    }
}

/// Logo is the brand logo of the workbench in the mode mode, height high with the proportions of its declared box.
#[derive(IntoElement)]
pub struct Logo {
    mode: SharedString,
    height: Pixels,
}

impl Logo {
    /// new returns the logo of the mode mode, dark or light.
    pub fn new(mode: impl Into<SharedString>, height: Pixels) -> Self {
        let mode = mode.into();
        let mode = if mode != "dark" && mode != "light" {
            fell_back(format!("the logo has no mode {mode}"), "dark".into())
        } else {
            mode
        };
        Self { mode, height }
    }
}

impl RenderOnce for Logo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The logo has colors of its own, so it is an image: an svg element draws one color, its text color.
        img(SharedString::from(format!("{LOGO_PATH}{}.svg", self.mode)))
            .flex_none()
            .h(self.height)
            .w(self.height * logo_shape())
    }
}

/// AutoFillGrid lays out its items as a grid of one auto-fill track of the spec, repeat(auto-fill, minmax(min, 1fr)) with the gap gap:
/// as many columns of at least min as its width holds, which share the width that the gaps leave, also when fewer items fill them, each
/// row as high as the first item, as the theme swatches of the settings tab are. GPUI lays out a grid only with a count of columns that the element gives before the layout
/// (GridTemplate of gpui-pre 0.3.15 holds a count and no auto-fill), so this element takes the count of columns from its own width.
/// It requests the layout of each item while its parent lays out, so each radio of a radio group registers with the group, takes the
/// height of a row from the first item, and places each item at its cell in its prepaint, as the uniform list of GPUI places its items.
pub struct AutoFillGrid {
    items: Vec<gpui_kit::AnyElement>,
    min: Pixels,
    gap: Pixels,
}

/// columns returns the count of the columns of at least min, gap apart, that the width width holds, at least one.
fn columns(width: Pixels, min: Pixels, gap: Pixels) -> usize {
    ((f32::from(width) + f32::from(gap)) / (f32::from(min) + f32::from(gap)))
        .floor()
        .max(1.) as usize
}

impl AutoFillGrid {
    /// new returns the grid of items in columns of at least min, gap apart.
    pub fn new(items: Vec<gpui_kit::AnyElement>, min: Pixels, gap: Pixels) -> Self {
        Self { items, min, gap }
    }
}

impl gpui_kit::Element for AutoFillGrid {
    type RequestLayoutState = Pixels;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui_kit::LayoutId, Pixels) {
        for item in &mut self.items {
            item.request_layout(window, cx);
        }
        // A row is as high as the first item at the least width of a column.
        let high = self.items.first_mut().map_or(px(0.), |item| {
            item.layout_as_root(
                gpui_kit::size(
                    gpui_kit::AvailableSpace::Definite(self.min),
                    gpui_kit::AvailableSpace::MinContent,
                ),
                window,
                cx,
            )
            .height
        });
        let (count, min, gap) = (self.items.len(), self.min, self.gap);
        let mut style = gpui_kit::Style::default();
        style.size.width = gpui_kit::relative(1.).into();
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            // default: a width that the layout does not fix takes the available width.
            let width = known.width.unwrap_or(match available.width {
                gpui_kit::AvailableSpace::Definite(width) => width,
                gpui_kit::AvailableSpace::MinContent => min,
                gpui_kit::AvailableSpace::MaxContent => {
                    min * count as f32 + gap * count.saturating_sub(1) as f32
                }
            });
            let rows = count.div_ceil(columns(width, min, gap));
            gpui_kit::size(
                width,
                high * rows as f32 + gap * rows.saturating_sub(1) as f32,
            )
        });
        (layout, high)
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        bounds: gpui_kit::Bounds<Pixels>,
        high: &mut Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let count = columns(bounds.size.width, self.min, self.gap);
        let wide = (bounds.size.width - self.gap * (count - 1) as f32) / count as f32;
        for (index, item) in self.items.iter_mut().enumerate() {
            let (row, column) = (index / count, index % count);
            item.layout_as_root(
                gpui_kit::size(
                    gpui_kit::AvailableSpace::Definite(wide),
                    gpui_kit::AvailableSpace::Definite(*high),
                ),
                window,
                cx,
            );
            let origin = bounds.origin
                + gpui_kit::Point::new(
                    (wide + self.gap) * column as f32,
                    (*high + self.gap) * row as f32,
                );
            item.prepaint_at(origin, window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        _: gpui_kit::Bounds<Pixels>,
        _: &mut Pixels,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for item in &mut self.items {
            item.paint(window, cx);
        }
    }
}

/// The handler of a hold: whether the pointer is on the held object.
type HoldHover = std::rc::Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Hold is the holding of a held object of the top layer (the look hold of docs/spec/components, F1987-25.28): the element id of the
/// object, the handler that the pointer on it and off it reports to, and the focus handle that it keeps, which holds the focus of its
/// items, as a toast that the pointer or the focus holds (docs/spec/notifications.md#toasts).
pub struct Hold {
    id: ElementId,
    hover: HoldHover,
    focus: Option<FocusHandle>,
}

impl Hold {
    /// new returns the hold of the object of the id id that reports the pointer to hover and keeps focus.
    pub fn new(
        id: impl Into<ElementId>,
        hover: impl Fn(&bool, &mut Window, &mut App) + 'static,
        focus: Option<&FocusHandle>,
    ) -> Self {
        Self {
            id: id.into(),
            hover: std::rc::Rc::new(hover),
            focus: focus.cloned(),
        }
    }

    /// on gives the div of a held object its id, its pointer handler and its focus handle; an object of no hold is its div.
    pub fn on(hold: Option<Hold>, object: Div) -> gpui_kit::AnyElement {
        let Some(hold) = hold else {
            return object.into_any_element();
        };
        let hover = hold.hover;
        // A press on the object outside its controls moves no keyboard focus into it, as on the page, where a toast takes no focus;
        // its close control and its action keep their own focus.
        let held = object
            .id(hold.id)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| {
                window.prevent_default()
            })
            .on_hover(move |hovered: &bool, window: &mut Window, cx: &mut App| {
                hover(hovered, window, cx)
            });
        match hold.focus {
            Some(focus) => held.track_focus(&focus).into_any_element(),
            None => held.into_any_element(),
        }
    }
}

/// RangeChange is the handler type of binder.rs that a generated range runs; a component file exports no GPUI type of its own.
use crate::binder::RangeChange;

/// RangeEvents is the subscription of a generated range to the events of its state, kept in the element state of the range: change
/// holds the handler of the last frame that drew the range.
struct RangeEvents {
    change: std::rc::Rc<RefCell<Option<RangeChange>>>,
    _subscription: gpui_kit::Subscription,
}

/// range_change runs change at each event of the range state state: a move gives its value, and the release its value with done. The
/// subscription is kept once per state, and each frame gives it the handler of that frame.
pub fn range_change(
    state: &gpui_kit::Entity<gpui_kit::base::slider::SliderState>,
    change: RangeChange,
    window: &mut Window,
    cx: &mut App,
) {
    use gpui_kit::base::slider::SliderEvent;
    let id = ElementId::Name(format!("range-change/{}", state.entity_id()).into());
    let events = window.use_keyed_state(id, cx, {
        let state = state.clone();
        move |window, cx| {
            let slot: std::rc::Rc<RefCell<Option<RangeChange>>> = std::rc::Rc::default();
            let subscription = cx.subscribe_in(&state, window, {
                let slot = slot.clone();
                move |_, _, event: &SliderEvent, window, cx| {
                    let (value, done) = match event {
                        SliderEvent::Change(moved) => (moved.end(), false),
                        SliderEvent::Release(released) => (released.end(), true),
                    };
                    let handler = slot.borrow().clone();
                    if let Some(handler) = handler {
                        handler(value, done, window, cx);
                    }
                }
            });
            RangeEvents {
                change: slot,
                _subscription: subscription,
            }
        }
    });
    *events.read(cx).change.borrow_mut() = Some(change);
}

#[cfg(test)]
mod choice_tests {
    use super::{SharedString, choice_or, take_draw_errors};

    /// A choice param of a generated component takes one of its values in every host: a value that is none of them queues one error of
    /// the drawing and draws the default, and the same wrong value again queues nothing (F1987-38.47).
    #[test]
    fn an_out_of_choice_value_queues_one_error_and_draws_the_fallback() {
        take_draw_errors();
        let choices = ["secondary", "primary", "ghost", "danger"];
        let drawn = choice_or(
            "controlsButton",
            "variant",
            SharedString::from("loud-f1987-38-47"),
            "secondary",
            &choices,
        );
        assert_eq!(drawn.as_ref(), "secondary");
        let kept = choice_or(
            "controlsButton",
            "variant",
            SharedString::from("ghost"),
            "secondary",
            &choices,
        );
        assert_eq!(kept.as_ref(), "ghost");
        choice_or(
            "controlsButton",
            "variant",
            SharedString::from("loud-f1987-38-47"),
            "secondary",
            &choices,
        );
        assert_eq!(
            take_draw_errors(),
            ["controlsButton variant loud-f1987-38-47 is not one of secondary, primary, ghost, danger"]
        );
    }
}
