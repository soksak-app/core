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
    App, AppContext, AssetSource, BoxShadow, Context, ElementId, FocusHandle, FontFallbacks,
    FontWeight, Hsla, IntoElement, ParentElement, Pixels, Render, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::{TestTextExt, Tooltip as TooltipBase, TypographyTokens},
    img, point, px, svg,
};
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
/// without a fill, stroked in the current color at `icon-stroke` with round caps and joins.
fn plugin_icon_svg(encoded: &str) -> Result<String, String> {
    let elements = hex::decode(encoded)
        // silent: a path that is no hexadecimal text is refused below with the path.
        .ok()
        // silent: elements that are no UTF-8 are refused below with the path.
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| format!("{PLUGIN_PATH}{encoded}.svg is no plugin icon path plugin/<hexadecimal UTF-8 elements>.svg"))?;
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{elements}</svg>"#,
        declarations().token("icon-stroke")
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
/// of each card in the current color at the stroke `picker-group-stroke`, the card at the index of the path filled.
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
        declarations().token("picker-group-stroke")
    ))
}

/// hex reads a color in the notation `#rrggbb` or `#rrggbbaa`.
pub fn hex(text: &str) -> Result<Rgba, String> {
    rgba(text).map(gpui_kit::rgba)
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
    /// acc_fg is the text color on the accent rail ([controls](../../../docs/spec/settings.md#controls)).
    pub acc_fg: Rgba,
    pub bw: Pixels,
    /// r is the radius of a card of the theme (`--r`).
    pub r: Pixels,
}

impl Palette {
    /// declared returns the colors of the theme theme in the mode mode (`dark` or `light`), with the border width and the radius of the
    /// theme.
    pub fn declared(theme: &str, mode: &str) -> Result<Self, String> {
        let declarations = declarations();
        let color = |token: &str| {
            declarations
                .theme_color(theme, mode, token)
                .map(gpui_kit::rgba)
        };
        let rail = color("rail")?;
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
            acc_fg: accent_foreground(rail),
            bw: px(declarations.theme_shape(theme, "bw")?),
            r: px(declarations.theme_shape(theme, "r")?),
        })
    }

    /// chip_on is the fill of a chosen choice: rail mixed with transparent at the chrome share chip-on-mix (`--chip-on`).
    pub fn chip_on(&self) -> Rgba {
        mix(
            self.rail,
            declarations().share("chip-on-mix"),
            transparent(),
        )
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

    /// text returns the frame text size whose chrome number at the base size is at_base, such as `text-caption-at-base`: the text
    /// size setting times that number over the chrome number `text-base`.
    pub fn text(&self, at_base: &str) -> Pixels {
        let declared = declarations();
        px(self.size * declared.number(at_base) / declared.number("text-base"))
    }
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

/// scale_step returns the step name of the scale at the text size size and the radius radius. A generated component names only a step
/// that the build declares, so an unknown name is a defect of the build.
fn scale_step(size: f32, radius: f32, name: &str) -> f32 {
    SCALE_STEPS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (size.to_bits(), radius.to_bits());
        if cache.as_ref().map(|(at, _)| *at) != Some(key) {
            *cache = Some((key, declarations().scale_steps(size, radius)));
        }
        let (_, steps) = cache.as_ref().expect("the steps were computed above");
        *steps
            .get(name)
            .unwrap_or_else(|| panic!("the scale has no step {name}"))
    })
}

impl FrameLook {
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

    /// opacity returns the alpha step name of the scale as an opacity, such as `alpha-3`, the opacity of a disabled control.
    pub fn opacity(&self, name: &str) -> f32 {
        scale_step(self.size, f32::from(self.palette.r), name)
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

    /// radius_small returns the radius of a tab and of a control of the chrome (`--r-xs`): the radius of the theme times the chrome
    /// number r-xs-ratio, in whole points.
    pub fn radius_small(&self) -> Pixels {
        px((f32::from(self.palette.r) * declarations().number("r-xs-ratio")).round())
    }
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

/// pop_shadow returns the shadow of the popover of the design, `.set-pop`: black at `set-pop-shadow-opacity`, `set-pop-shadow-y`
/// below the surface and blurred by `set-pop-shadow-blur`.
pub fn pop_shadow() -> BoxShadow {
    let d = declarations();
    BoxShadow {
        color: Hsla::from(gpui_kit::rgba(0x000000ff)).opacity(d.number("set-pop-shadow-opacity")),
        offset: point(px(0.), d.length("set-pop-shadow-y")),
        blur_radius: d.length("set-pop-shadow-blur"),
        spread_radius: px(0.),
        inset: false,
    }
}

/// Tooltip is the tooltip of an element, the `title` of the page workbench, which the web view draws as the tooltip of the platform
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the popup `gpui_base::Tooltip`, which gives the role
/// `tooltip`, in the frame of the popover of the design, the border of the theme width in edge, the radius `set-pop-r`, the fill card
/// and the shadow of [pop_shadow], around its text in fg at the small text size with the line height `line-height-tight`, inside
/// the padding `u-2` above and below and `u-4` at the sides, one line for each line of the text. An element takes it through
/// [Tipped], so GPUI shows it at the pointer after its delay and hides it on a leave, a press, a scroll and a key press.
pub struct Tooltip {
    text: SharedString,
    look: Look,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let size = self.look.text("text-small-at-base");
        TooltipBase::new("tooltip")
            .py(d.length("u-2"))
            .px(d.length("u-4"))
            .border(p.bw)
            .border_color(p.edge)
            .rounded(d.length("set-pop-r"))
            .bg(p.card)
            .shadow(vec![pop_shadow()])
            .text_size(size)
            .line_height(px(f32::from(size) * d.number("line-height-tight")))
            .text_color(p.fg)
            .whitespace_nowrap()
            .child(self.text.clone())
            .test_text(self.text.clone())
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
/// GPUI resolves no CSS generic family. The generic families take the families of the default typography of gpui-base
/// (`TypographyTokens`): `monospace` and `ui-monospace` its mono family, which it names for each platform (Menlo, Consolas or DejaVu
/// Sans Mono), and `sans-serif`, `ui-sans-serif`, `system-ui` and the names of the system font of WebKit and Blink (`-apple-system`,
/// `BlinkMacSystemFont`) its sans family `.SystemUIFont`, which the text system of each platform resolves itself to the system UI
/// font (`font_name_with_fallbacks` of `text_system.rs`, `.SystemUIFont` of `direct_write.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct FontStack {
    families: Vec<SharedString>,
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
        for family in parsed {
            let name = match &family {
                FontFamily::Monospace => typography.mono.clone(),
                FontFamily::SansSerif => typography.sans.clone(),
                FontFamily::Named(name) => match name.as_str() {
                    "ui-monospace" => typography.mono.clone(),
                    "ui-sans-serif" | "system-ui" | "-apple-system" | "BlinkMacSystemFont" => {
                        typography.sans.clone()
                    }
                    "ui-serif" | "ui-rounded" => return Err(unresolved(stack, name)),
                    _ => SharedString::from(name.clone()),
                },
                FontFamily::Serif | FontFamily::Cursive | FontFamily::Fantasy => {
                    return Err(unresolved(stack, &family.to_string()));
                }
            };
            if !families.contains(&name) {
                families.push(name);
            }
        }
        if families.is_empty() {
            return Err(format!("the font stack {stack:?} names no family"));
        }
        Ok(Self { families })
    }

    /// declared reads the font stack stack of `workbench.json`; a stack that [FontStack::read] refuses is an error of the declaration.
    pub fn declared(stack: &str) -> Self {
        Self::read(stack).expect("workbench.json")
    }

    /// families returns the families of the stack in their order.
    pub fn families(&self) -> &[SharedString] {
        &self.families
    }

    /// choose returns the family and the fallbacks of the stack over the families held: the first family that the text system
    /// holds, with the sans family of gpui-base held always, and the held families after it. A stack without a held family takes its
    /// first family, which GPUI replaces with its own fallback stack and logs.
    pub fn choose(&self, held: &HashSet<String>) -> (SharedString, FontFallbacks) {
        let sans = TypographyTokens::default().sans;
        let is_held = |family: &SharedString| *family == sans || held.contains(family.as_ref());
        let Some(at) = self.families.iter().position(is_held) else {
            return (self.families[0].clone(), FontFallbacks::default());
        };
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

/// unresolved returns the error of the stack stack that names the generic family generic, which GPUI does not resolve.
fn unresolved(stack: &str, generic: &str) -> String {
    format!(
        "the font stack {stack:?} names the generic family {generic}, which GPUI resolves on no platform"
    )
}

/// StackFont gives an element the family and the fallbacks of a font stack.
pub trait StackFont: Styled + Sized {
    /// stack_font sets the family and the fallbacks that stack takes over the font families of the text system of this thread
    /// ([read_font_families]) as the font of the element and its children; the weight and the style stay as the element sets them.
    fn stack_font(mut self, stack: &FontStack) -> Self {
        let (family, fallbacks) = FONT_FAMILIES.with(|held| match &*held.borrow() {
            Some(held) => stack.choose(held),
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

/// INPUT_DIM is the alpha at which the input of gpui-base draws its text and its placeholder while it is disabled (gpui-base 0.12.0
/// src/input/base/element.rs:3792 and :4004): a generated field draws its frame at the opacity of its disabled state over this half
/// ([host parity](../../../docs/spec/host-parity.md#components-from-one-spec)).
pub const INPUT_DIM: f32 = 0.5;

/// input_dim returns color at INPUT_DIM of its alpha, the background and the border of the frame of a disabled field, so they show at
/// the opacity of the state as its text does.
pub fn input_dim(color: Rgba) -> Rgba {
    Rgba {
        a: color.a * INPUT_DIM,
        ..color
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
    let declarations = declarations();
    if luminance > declarations.number("acc-fg-threshold") {
        gpui_kit::rgba(declarations.rgba("acc-fg-on-light"))
    } else {
        gpui_kit::rgba(declarations.rgba("acc-fg-on-dark"))
    }
}

/// icon_svg returns the SVG document of the declared icon name with the stroke width stroke, as designIcon of the page workbench
/// draws it: a 16 by 16 box whose elements stroke in the current color.
pub fn icon_svg(name: &str, stroke: &str) -> String {
    icon_on_box(name, "16", stroke)
}

/// icon_on_box returns the SVG document of the declared icon name on a square box of the side side with the stroke width stroke: the
/// icons of Lucide that the chrome draws have the box 24.
pub fn icon_on_box(name: &str, side: &str, stroke: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="0 0 {side} {side}" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        declarations().icon(name)
    )
}

/// head_icon_svg returns the SVG document of the declared icon name as a button of a card head draws it, the `.chrome__act` and
/// `.chrome__more` of the page workbench: on the box 16, with its lines stroked at the stroke width stroke, or filled without a stroke
/// when stroke is None, and the `.half` part of a split icon filled in the current color without a stroke at the opacity
/// `card-act-half-opacity`.
pub fn head_icon_svg(name: &str, stroke: Option<&str>) -> String {
    let declared = declarations();
    let half = format!(
        r#"fill="currentColor" stroke="none" opacity="{}""#,
        declared.number("card-act-half-opacity")
    );
    let paint = match stroke {
        Some(stroke) => format!(
            r#"fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round""#
        ),
        None => r#"fill="currentColor" stroke="none""#.to_string(),
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" {paint}>{}</svg>"#,
        declared.icon(name).replace(r#"class="half""#, &half)
    )
}

/// logo_svg returns the SVG document of the brand logo in the mode mode: the declared icon brand-logo in its box brand-logo-box, with
/// the brand text color of the mode (brand-text-dark or brand-text-light) for the current color.
pub fn logo_svg(mode: &str) -> String {
    let declared = declarations();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{}">{}</svg>"#,
        declared.token("brand-logo-box"),
        declared.icon("brand-logo").replace(
            "currentColor",
            declared.token(&format!("brand-text-{mode}"))
        )
    )
}

/// logo_shape returns the width over the height of the box brand-logo-box.
pub fn logo_shape() -> f32 {
    let box_text = declarations().token("brand-logo-box");
    let numbers: Vec<f32> = match box_text
        .split_whitespace()
        .map(|number| number.parse::<f32>())
        .collect::<Result<_, _>>()
    {
        Ok(numbers) => numbers,
        Err(_) => {
            panic!("workbench.json: chrome token brand-logo-box is {box_text:?}, not four numbers")
        }
    };
    match numbers[..] {
        [_, _, wide, high] if high > 0. => wide / high,
        _ => panic!(
            "workbench.json: chrome token brand-logo-box is {box_text:?}, not four numbers with a height"
        ),
    }
}

/// DeclaredIcons is the asset source of the declared icons: the path `icons/<name>.svg` gives the SVG document of the icon name at
/// the stroke width of the design icons, `icons/<side>/<stroke>/<name>.svg` the icon on the box side with the stroke width stroke,
/// `icons/head/<stroke>/<name>.svg` and `icons/head/fill/<name>.svg` the icon of a card head button ([head_icon_svg]),
/// `logo/<mode>.svg` the brand logo of the mode, a [plane_map] path the map of the cards of a plane, and a [plugin_icon] path the
/// icon of a plugin. The application installs it,
/// so an [Icon], a [Logo] and the heading of a group of the picker find their documents.
pub struct DeclaredIcons;

/// The prefix of the asset path of the brand logo, which [DeclaredIcons] serves.
const LOGO_PATH: &str = "logo/";

/// The segment of the asset path of a card head icon after `icons/`.
const HEAD_PATH: &str = "head";

/// The segment of the asset path of a filled card head icon in place of its stroke width.
const HEAD_FILL: &str = "fill";

/// The stroke width of a design icon (designIcon of the page workbench).
const DESIGN_STROKE: &str = "1.6";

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
        let (side, stroke, name) = match file.split('/').collect::<Vec<_>>()[..] {
            [name] => ("16", DESIGN_STROKE, name),
            [HEAD_PATH, paint, name] => {
                let stroke = match paint {
                    HEAD_FILL => None,
                    stroke if stroke.parse::<f32>().is_ok() => Some(stroke),
                    _ => {
                        return Err(std::io::Error::other(format!(
                            "{path}: the stroke {paint} is no number and no {HEAD_FILL}"
                        ))
                        .into());
                    }
                };
                if !declarations().has_icon(name) {
                    return Err(std::io::Error::other(format!(
                        "workbench.json declares no icon {name}"
                    ))
                    .into());
                }
                return Ok(Some(Cow::Owned(head_icon_svg(name, stroke).into_bytes())));
            }
            [side, stroke, name] => (side, stroke, name),
            _ => {
                return Err(std::io::Error::other(format!(
                    "{path} is no icon path icons/<name>.svg or icons/<side>/<stroke>/<name>.svg"
                ))
                .into());
            }
        };
        if side.parse::<u32>().is_err() || stroke.parse::<f32>().is_err() {
            return Err(std::io::Error::other(format!(
                "{path}: the box side {side} or the stroke {stroke} is no number"
            ))
            .into());
        }
        if !declarations().has_icon(name) {
            return Err(
                std::io::Error::other(format!("workbench.json declares no icon {name}")).into(),
            );
        }
        Ok(Some(Cow::Owned(
            icon_on_box(name, side, stroke).into_bytes(),
        )))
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

/// drawn_icon returns the asset path of the declared icon name on the square box of the side side with the stroke width of the chrome
/// number stroke, which [DeclaredIcons] serves.
pub fn drawn_icon(name: &str, side: &str, stroke: &str) -> String {
    let stroke = declarations().token(stroke);
    format!("{ICON_PATH}{side}/{stroke}/{name}.svg")
}

/// Icon is a declared icon in a square of the side size, drawn in the color color.
#[derive(IntoElement, Clone, Debug, PartialEq)]
pub struct Icon {
    name: SharedString,
    size: Pixels,
    color: Rgba,
    path: SharedString,
}

impl Icon {
    /// new returns the declared icon name. The name must be an icon of `workbench.json`.
    pub fn new(name: impl Into<SharedString>, size: Pixels, color: Rgba) -> Self {
        let name = name.into();
        declarations().icon(&name);
        Self {
            path: format!("{ICON_PATH}{name}.svg").into(),
            name,
            size,
            color,
        }
    }

    /// drawn draws the icon on the square box of the side side with the stroke width of the chrome number stroke, in place of the box
    /// and the stroke of the design icons.
    pub fn drawn(mut self, side: &'static str, stroke: &str) -> Self {
        self.path = drawn_icon(&self.name, side, stroke).into();
        self
    }

    /// head draws the icon as a card head button draws a tool, with the stroke width of the chrome number stroke and the half of a
    /// split icon filled ([head_icon_svg]).
    pub fn head(mut self, stroke: &str) -> Self {
        let stroke = declarations().token(stroke);
        self.path = format!("{ICON_PATH}{HEAD_PATH}/{stroke}/{}.svg", self.name).into();
        self
    }

    /// head_filled draws the icon as the tool menu button of a card head draws it, filled without a stroke ([head_icon_svg]).
    pub fn head_filled(mut self) -> Self {
        self.path = format!("{ICON_PATH}{HEAD_PATH}/{HEAD_FILL}/{}.svg", self.name).into();
        self
    }

    /// path returns the asset path of the document of the icon, which [DeclaredIcons] serves.
    pub fn path(&self) -> SharedString {
        self.path.clone()
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(self.path)
            .flex_none()
            .size(self.size)
            .text_color(self.color)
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
        if mode != "dark" && mode != "light" {
            panic!("the logo has no mode {mode}");
        }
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
