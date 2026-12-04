//! The shared base of the component set of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)):
//! the declared measures, tokens and icons that every component reads from `workbench.json`, the colors of the applied theme and the
//! declared icon. A component takes each measure from the declaration that the page workbench reads as a CSS token, so no component
//! keeps a constant that repeats a declaration.

use std::{borrow::Cow, sync::OnceLock};

use gpui_kit::{
    App, AssetSource, IntoElement, Pixels, RenderOnce, Rgba, SharedString, Styled, Window, px, svg,
};
use serde_json::{Map, Value};

/// The declaration of the workbench that the page workbench reads as `workbench.json`.
const WORKBENCH_DECLARATION: &str = include_str!("../../workbench/workbench.json");

/// The prefix of the asset path of a declared icon, which [DeclaredIcons] serves.
const ICON_PATH: &str = "icons/";

/// Declared holds the parts of `workbench.json` that the components read: the chrome tokens, the themes and the icons.
pub struct Declared {
    chrome: Map<String, Value>,
    themes: Vec<Value>,
    icons: Map<String, Value>,
}

/// declared returns the declaration of the workbench. The declaration is part of the build, so a declaration that does not parse
/// or lacks a part is a defect of the build, and the first read stops with the file and what it found.
pub fn declared() -> &'static Declared {
    static DECLARED: OnceLock<Declared> = OnceLock::new();
    DECLARED.get_or_init(|| {
        Declared::parse(WORKBENCH_DECLARATION).unwrap_or_else(|error| panic!("{error}"))
    })
}

impl Declared {
    /// parse reads the chrome tokens, the themes and the icons of the declaration text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut root: Map<String, Value> =
            serde_json::from_str(text).map_err(|error| format!("workbench.json: {error}"))?;
        let mut part = |name: &str| {
            root.remove(name)
                .ok_or_else(|| format!("workbench.json declares no {name}"))
        };
        let chrome = match part("chrome")? {
            Value::Object(chrome) => chrome,
            other => return Err(format!("workbench.json: chrome is {other}, not an object")),
        };
        let themes = match part("themes")? {
            Value::Array(themes) => themes,
            other => return Err(format!("workbench.json: themes is {other}, not a list")),
        };
        let icons = match part("icons")? {
            Value::Object(icons) => icons,
            other => return Err(format!("workbench.json: icons is {other}, not an object")),
        };
        Ok(Self {
            chrome,
            themes,
            icons,
        })
    }

    /// token returns the text of the chrome token name.
    pub fn token(&self, name: &str) -> &str {
        match self.chrome.get(name) {
            Some(Value::String(text)) => text,
            Some(other) => panic!("workbench.json: chrome token {name} is {other}, not a text"),
            None => panic!("workbench.json declares no chrome token {name}"),
        }
    }

    /// number returns the chrome token name as a number: a length in points without its unit `px`, or a plain number such as an
    /// opacity or a weight.
    pub fn number(&self, name: &str) -> f32 {
        let text = self.token(name);
        text.strip_suffix("px")
            .unwrap_or(text)
            .parse()
            .unwrap_or_else(|_| panic!("workbench.json: chrome token {name} is {text:?}, not a number or a length in px"))
    }

    /// length returns the chrome token name, a length in points.
    pub fn length(&self, name: &str) -> Pixels {
        let text = self.token(name);
        if !text.ends_with("px") {
            panic!("workbench.json: chrome token {name} is {text:?}, not a length in px");
        }
        px(self.number(name))
    }

    /// share returns the chrome token name, a percentage such as `28%`, as a share from 0 to 1.
    pub fn share(&self, name: &str) -> f32 {
        let text = self.token(name);
        let percent: f32 = text
            .strip_suffix('%')
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| {
                panic!("workbench.json: chrome token {name} is {text:?}, not a percentage")
            });
        percent / 100.
    }

    /// color returns the chrome token name, a color in hexadecimal notation.
    pub fn color(&self, name: &str) -> Rgba {
        hex(self.token(name))
            .unwrap_or_else(|error| panic!("workbench.json: chrome token {name}: {error}"))
    }

    /// icon returns the SVG elements of the declared icon name.
    pub fn icon(&self, name: &str) -> &str {
        match self.icons.get(name) {
            Some(Value::String(elements)) => elements,
            Some(other) => panic!("workbench.json: icon {name} is {other}, not a text"),
            None => panic!("workbench.json declares no icon {name}"),
        }
    }

    /// palette returns the colors of the theme theme in the mode mode (`dark` or `light`), with the border width of the theme.
    pub fn palette(&self, theme: &str, mode: &str) -> Result<Palette, String> {
        let found = self
            .themes
            .iter()
            .find(|candidate| candidate.get("name").and_then(Value::as_str) == Some(theme))
            .ok_or_else(|| format!("workbench.json declares no theme {theme}"))?;
        let colors = found
            .get(mode)
            .and_then(Value::as_object)
            .ok_or_else(|| format!("workbench.json: theme {theme} declares no mode {mode}"))?;
        let color = |name: &str| -> Result<Rgba, String> {
            let text = colors.get(name).and_then(Value::as_str).ok_or_else(|| {
                format!("workbench.json: theme {theme} declares no {name} for mode {mode}")
            })?;
            hex(text)
                .map_err(|error| format!("workbench.json: theme {theme} {mode} {name}: {error}"))
        };
        let bw = found
            .get("shape")
            .and_then(|shape| shape.get("bw"))
            .and_then(Value::as_str)
            .and_then(|text| text.strip_suffix("px"))
            .and_then(|number| number.parse::<f32>().ok())
            .ok_or_else(|| format!("workbench.json: theme {theme} declares no shape bw in px"))?;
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
            bw: px(bw),
        })
    }
}

/// hex reads a color in the notation `#rrggbb` or `#rrggbbaa`.
pub fn hex(text: &str) -> Result<Rgba, String> {
    let digits = text
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6 || digits.len() == 8);
    let value = digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("{text:?} is not a color #rrggbb or #rrggbbaa"))?;
    let value = if text.len() == 7 {
        value << 8 | 0xff
    } else {
        value
    };
    Ok(gpui_kit::rgba(value))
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
}

impl Palette {
    /// chip_on is the fill of a chosen choice: rail mixed with transparent at the chrome share chip-on-mix (`--chip-on`).
    pub fn chip_on(&self) -> Rgba {
        mix(self.rail, declared().share("chip-on-mix"), transparent())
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
    /// text returns the frame text size whose chrome number at the base size is at_base, such as `text-caption-at-base`: the text
    /// size setting times that number over the chrome number `text-base`.
    pub fn text(&self, at_base: &str) -> Pixels {
        let declared = declared();
        px(self.size * declared.number(at_base) / declared.number("text-base"))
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
    let declared = declared();
    if luminance > declared.number("acc-fg-threshold") {
        declared.color("acc-fg-on-light")
    } else {
        declared.color("acc-fg-on-dark")
    }
}

/// icon_svg returns the SVG document of the declared icon name with the stroke width stroke, as designIcon of the page workbench
/// draws it: a 16 by 16 box whose elements stroke in the current color.
pub fn icon_svg(name: &str, stroke: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        declared().icon(name)
    )
}

/// DeclaredIcons is the asset source of the declared icons: the path `icons/<name>.svg` gives the SVG document of the icon name at
/// the stroke width of the design icons. The application installs it, so an [Icon] finds its document.
pub struct DeclaredIcons;

/// The stroke width of a design icon (designIcon of the page workbench).
const DESIGN_STROKE: &str = "1.6";

impl AssetSource for DeclaredIcons {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path
            .strip_prefix(ICON_PATH)
            .and_then(|file| file.strip_suffix(".svg"))
        else {
            return Ok(None);
        };
        if !declared().icons.contains_key(name) {
            return Err(
                std::io::Error::other(format!("workbench.json declares no icon {name}")).into(),
            );
        }
        Ok(Some(Cow::Owned(icon_svg(name, DESIGN_STROKE).into_bytes())))
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        if !ICON_PATH.starts_with(path) && !path.starts_with(ICON_PATH) {
            return Ok(Vec::new());
        }
        Ok(declared()
            .icons
            .keys()
            .map(|name| format!("{ICON_PATH}{name}.svg").into())
            .collect())
    }
}

/// Icon is a declared icon in a square of the side size, drawn in the color color.
#[derive(IntoElement)]
pub struct Icon {
    name: SharedString,
    size: Pixels,
    color: Rgba,
}

impl Icon {
    /// new returns the declared icon name. The name must be an icon of `workbench.json`.
    pub fn new(name: impl Into<SharedString>, size: Pixels, color: Rgba) -> Self {
        let name = name.into();
        declared().icon(&name);
        Self { name, size, color }
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(SharedString::from(format!("{ICON_PATH}{}.svg", self.name)))
            .flex_none()
            .size(self.size)
            .text_color(self.color)
    }
}
