//! The shared base of the component set: the declarations that the components read, the colors of a theme, the color mix of CSS, the
//! text color on the accent and the declared icons ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/tooltip.rs"]
mod tooltip_place;
#[path = "support/window.rs"]
mod window;

use std::{collections::HashSet, time::Duration};

use gpui_kit::{
    AssetSource, Hsla, InteractiveElement, IntoElement, Modifiers, MouseButton, Pixels, Point,
    Rgba, SharedString, Styled, TestAppContext, VisualTestContext,
    base::{TypographyTokens, test_support},
    div, point, px,
};
use serde_json::Value;
use soksak_workbench_gpuikit::{
    components::{
        DeclaredIcons, FontStack, FrameLook, Icon, Look, Palette, StackFont, Tipped,
        accent_foreground, head_icon_document, hex, icon_document, logo_shape, logo_svg, mix,
        part_focus, take_draw_errors, transparent,
    },
    declarations::declarations,
};

fn case_file(name: &str) -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn workbench() -> Value {
    let path = format!("{}/src/workbench.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn rgba_hex(color: Rgba) -> String {
    let byte = |channel: f32| (channel * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

#[test]
// contract: accent-foreground.every-case
fn the_text_on_an_accent_follows_the_luminance_of_the_accent() {
    let cases = case_file("accent-foreground.json");
    for case in cases["cases"].as_array().unwrap() {
        let accent = hex(case["accent"].as_str().unwrap()).unwrap();
        assert_eq!(
            rgba_hex(accent_foreground(accent)),
            case["returns"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn every_theme_gives_a_palette_in_both_modes() {
    let root = workbench();
    let modes: Vec<&str> = root["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mode| mode.as_str().unwrap())
        .collect();
    for theme in root["themes"].as_array().unwrap() {
        let name = theme["name"].as_str().unwrap();
        for mode in &modes {
            let palette = Palette::declared(name, mode).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(
                rgba_hex(palette.rail),
                theme[mode]["rail"].as_str().unwrap()[..7]
            );
            assert_eq!(palette.acc_fg, accent_foreground(palette.rail));
            assert_eq!(
                palette.bw,
                px(theme["shape"]["bw"]
                    .as_str()
                    .unwrap()
                    .trim_end_matches("px")
                    .parse()
                    .unwrap())
            );
        }
    }
}

#[test]
fn an_unknown_theme_or_mode_is_refused_with_its_name() {
    assert_eq!(
        Palette::declared("none", "dark").unwrap_err(),
        "workbench.json declares no theme none"
    );
    assert_eq!(
        Palette::declared("midnight", "dim").unwrap_err(),
        "the color scheme \"dim\" is neither dark nor light"
    );
}

#[test]
fn a_color_that_is_not_hexadecimal_is_refused() {
    assert_eq!(hex("#1e1e1e").unwrap(), gpui_kit::rgba(0x1e1e1eff));
    assert_eq!(hex("#4a50d02b").unwrap(), gpui_kit::rgba(0x4a50d02b));
    assert_eq!(
        hex("red").unwrap_err(),
        "\"red\" is not a color #rrggbb or #rrggbbaa"
    );
    assert_eq!(
        hex("#12345").unwrap_err(),
        "\"#12345\" is not a color #rrggbb or #rrggbbaa"
    );
}

#[test]
fn the_tokens_read_lengths_numbers_and_shares() {
    let d = declarations();
    assert_eq!(d.length("field-h"), px(28.));
    assert_eq!(d.number("set-disabled-opacity"), 0.45);
    assert_eq!(d.number("set-btn-weight"), 500.);
    assert_eq!(d.number("alpha-3"), 0.25);
}

#[test]
fn a_mix_with_transparent_keeps_the_color_at_its_share_of_opacity() {
    let rail = hex("#7b82ff").unwrap();
    let mixed = mix(rail, 0.22, transparent());
    assert_eq!(rgba_hex(mixed), "#7b82ff");
    assert!((mixed.a - 0.22).abs() < 1e-6);
    // Two opaque colors mix channel by channel.
    let half = mix(hex("#ffffff").unwrap(), 0.5, hex("#000000").unwrap());
    assert_eq!((half.r, half.g, half.b, half.a), (0.5, 0.5, 0.5, 1.));
    assert_eq!(mix(transparent(), 0.5, transparent()), transparent());
}

#[test]
fn a_frame_text_size_scales_its_number_at_the_base_size() {
    let palette = Palette::declared("midnight", "dark").unwrap();
    let look = Look { palette, size: 13. };
    assert_eq!(look.text("text-caption-at-base"), px(10.));
    let look = Look { palette, size: 26. };
    assert_eq!(look.text("text-caption-at-base"), px(20.));
}

#[test]
fn the_icon_source_serves_each_declared_icon() {
    let icons = DeclaredIcons;
    let search = icons.load("icons/search.svg").unwrap().unwrap();
    assert_eq!(
        std::str::from_utf8(&search).unwrap(),
        icon_document("search", "design")
    );
    assert!(icon_document("search", "design").contains(declarations().icon("search")));
    assert!(icons.load("other/search.svg").unwrap().is_none());
    assert_eq!(
        icons.load("icons/none.svg").unwrap_err().to_string(),
        "workbench.json declares no icon none"
    );
    let listed = icons.list("icons/").unwrap();
    assert_eq!(
        listed.len(),
        workbench()["icons"].as_object().unwrap().len()
    );
    assert!(listed.iter().any(|path| path == "icons/search.svg"));
}

#[test]
fn the_frame_look_grows_its_lengths_and_texts_with_the_frame_factor() {
    let palette = Palette::declared("midnight", "dark").unwrap();
    let look = FrameLook {
        palette,
        size: 13.,
        frame: 1.5,
    };
    assert_eq!(look.length("space-tab-h"), px(33.));
    assert_eq!(look.text("bar-tab-at-base"), px(11.5 * 1.5));
    // A line is the whole points of the text size times line-height 1.45: 12 × 1.45 = 17.4 is a line of 17.
    assert_eq!(look.line(px(12.)), px(17.));
    // The radius of a tab is the radius step r-2 of the theme radius 10, 10 less two units of 2.
    assert_eq!(palette.r, px(10.));
    assert_eq!(look.radius_small(), px(6.));
    let fail = workbench()["themes"][0]["dark"]["fail"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(rgba_hex(palette.fail), fail[..7]);
}

#[test]
fn the_icon_source_serves_an_icon_at_a_named_stroke_and_the_logo() {
    let icons = DeclaredIcons;
    let bell = icons.load("icons/act/bell.svg").unwrap().unwrap();
    assert_eq!(
        std::str::from_utf8(&bell).unwrap(),
        icon_document("bell", "act")
    );
    assert!(icon_document("bell", "act").contains(
        r#"width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5""#
    ));
    assert_eq!(
        icons.load("icons/x/bell.svg").unwrap_err().to_string(),
        "icons/x/bell.svg: workbench.json declares no icon stroke x"
    );
    let logo = icons.load("logo/light.svg").unwrap().unwrap();
    let logo = std::str::from_utf8(&logo).unwrap();
    assert_eq!(logo, logo_svg("light"));
    assert!(logo.starts_with(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="323" height="80" viewBox="0 0 323 80">"#
    ));
    assert!(!logo.contains("currentColor"));
    assert_eq!(logo_shape(), 323. / 80.);
    assert_eq!(
        icons.load("logo/dim.svg").unwrap_err().to_string(),
        "logo/dim.svg: the logo has no mode dim"
    );
}

#[test]
fn the_icon_source_serves_a_head_icon_with_its_half_and_the_filled_tool_menu_icon() {
    let icons = DeclaredIcons;
    let half = format!(
        r#"fill="currentColor" stroke="none" opacity="{}""#,
        declarations().number("card-act-half-opacity")
    );
    let split = icons
        .load("icons/head/icon/card-split-x.svg")
        .unwrap()
        .unwrap();
    let split = std::str::from_utf8(&split).unwrap();
    assert_eq!(split, head_icon_document("card-split-x", "icon"));
    assert!(
        split.contains(
            r#"viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3""#
        ),
        "the head icon strokes its lines: {split}"
    );
    assert!(
        split.contains(&format!(r#"<rect {half} x="2" y="3""#)),
        "the half of a split icon is filled at card-act-half-opacity: {split}"
    );
    assert!(!split.contains("class="), "{split}");
    // The tool menu icon is filled by the shape of its declaration, at any named stroke.
    let more = icons
        .load("icons/head/icon/card-more.svg")
        .unwrap()
        .unwrap();
    let more = std::str::from_utf8(&more).unwrap();
    assert_eq!(more, head_icon_document("card-more", "icon"));
    assert!(
        more.contains(r#"viewBox="0 0 16 16" fill="currentColor" stroke="none">"#),
        "the tool menu icon is filled: {more}"
    );
    assert_eq!(
        icons
            .load("icons/head/x/card-more.svg")
            .unwrap_err()
            .to_string(),
        "icons/head/x/card-more.svg: workbench.json declares no icon stroke x"
    );
    assert_eq!(
        Icon::new("card-split-x", px(14.))
            .head("icon")
            .path(),
        "icons/head/icon/card-split-x.svg"
    );
}

/// held returns the set of the font families that a text system holds.
fn held(families: &[&str]) -> HashSet<String> {
    families.iter().map(|family| family.to_string()).collect()
}

/// chosen returns the family and the fallbacks that stack takes over the held families, as texts.
fn chosen(stack: &FontStack, families: &[&str]) -> (String, Vec<String>) {
    let (family, fallbacks) = stack.choose(&held(families));
    (family.to_string(), fallbacks.fallback_list().to_vec())
}

/// generic returns the family that a generic family of CSS reads on the platform of the test: the family that `genericFonts` of
/// `workbench.json` names for it there, or the family of the default typography of gpui-base where it names none, or None.
fn generic(name: &str) -> Option<String> {
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    if let Some(declared) = workbench()["genericFonts"][platform][name].as_str() {
        return Some(declared.to_string());
    }
    let typography = TypographyTokens::default();
    match name {
        "monospace" | "ui-monospace" => Some(typography.mono.to_string()),
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "BlinkMacSystemFont" => {
            Some(typography.sans.to_string())
        }
        _ => None,
    }
}

/// declared reports whether `genericFonts` names a family for the generic family name on the platform of the test.
fn declared(name: &str) -> bool {
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    workbench()["genericFonts"][platform][name].is_string()
}

/// A declared font stack takes its first family that the text system holds as the family and the held families after it as the
/// fallbacks, as a CSS font-family list takes its first available family for each character; a system font that `genericFonts`
/// names takes no fallbacks, as its system cascade draws every character in WebKit
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[test]
fn a_font_stack_takes_its_first_held_family_and_the_held_families_after_it() {
    // The families of the declared ui-mono-font after its generic family.
    let mono = declarations().token("ui-mono-font");
    let named = mono.split_once(',').unwrap().1;
    let stack = FontStack::read(named).unwrap();
    let mut fallbacks = vec!["D2Coding".to_string(), "Consolas".to_string()];
    if declared("monospace") {
        fallbacks.push(generic("monospace").unwrap());
    }
    assert_eq!(
        chosen(&stack, &["Consolas", "D2Coding", "JetBrains Mono"]),
        ("JetBrains Mono".to_string(), fallbacks)
    );
    let ui_mono = FontStack::read(mono).unwrap();
    if declared("ui-monospace") {
        assert_eq!(
            chosen(&ui_mono, &["Consolas", "D2Coding", "JetBrains Mono"]),
            (generic("ui-monospace").unwrap(), Vec::new())
        );
    }
    let jet = FontStack::read("'JetBrains Mono','Fira Code',ui-monospace,monospace").unwrap();
    let system_mono = generic("ui-monospace").unwrap();
    let mut after = vec![system_mono.clone()];
    if generic("monospace").unwrap() != system_mono {
        after.push(generic("monospace").unwrap());
    }
    assert_eq!(
        chosen(&jet, &["Fira Code", &system_mono]),
        ("Fira Code".to_string(), after)
    );
}

/// The generic families of CSS take the families that `genericFonts` names for the platform, and where it names none the families
/// that GPUI resolves, which `gpui-base` declares as its default typography: ui-monospace and monospace its mono family, and
/// system-ui, ui-sans-serif, sans-serif and the system font names of WebKit and Blink its sans family `.SystemUIFont`, which the text
/// system of GPUI resolves itself. A family stands once in a stack.
#[test]
fn the_generic_families_take_the_families_that_gpui_resolves() {
    let names = |stack: &str| -> Vec<String> {
        FontStack::read(stack)
            .unwrap()
            .families()
            .iter()
            .map(SharedString::to_string)
            .collect()
    };
    let mut mono = Vec::new();
    for family in [
        generic("ui-monospace").unwrap(),
        "SFMono-Regular".to_string(),
        "Menlo".to_string(),
        generic("monospace").unwrap(),
    ] {
        if !mono.contains(&family) {
            mono.push(family);
        }
    }
    assert_eq!(names("ui-monospace,SFMono-Regular,Menlo,monospace"), mono);
    let system = generic("-apple-system").unwrap();
    let mut ui = vec![system.clone(), "Apple SD Gothic Neo".to_string()];
    for family in [generic("system-ui").unwrap(), generic("sans-serif").unwrap()] {
        if !ui.contains(&family) {
            ui.push(family);
        }
    }
    let ui_font = FontStack::read(declarations().token("ui-font")).unwrap();
    assert_eq!(names(declarations().token("ui-font")), ui);
    let fallbacks = if declared("-apple-system") {
        Vec::new()
    } else {
        vec!["Apple SD Gothic Neo".to_string()]
    };
    assert_eq!(
        chosen(&ui_font, &["Apple SD Gothic Neo"]),
        (system.clone(), fallbacks)
    );
    let sans = FontStack::read("ui-sans-serif,-apple-system,'Segoe UI',sans-serif").unwrap();
    assert_eq!(chosen(&sans, &[]).0, generic("ui-sans-serif").unwrap());
}

/// A generic family of CSS takes the family that `genericFonts` of `workbench.json` declares for the platform, the family that WebKit
/// draws for it there, so `ui-monospace` draws the system mono font on macOS as the page workbench does, not the mono family of
/// gpui-base (Menlo). The text system lists no family whose name starts with a dot, so a declared generic family counts as held
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set), F2165).
#[cfg(target_os = "macos")]
#[test]
fn a_generic_family_takes_the_family_that_the_spec_declares_for_the_platform() {
    let table = workbench()["genericFonts"]["darwin"].clone();
    let declared = |generic: &str| table[generic].as_str().unwrap().to_string();
    assert_eq!(declared("ui-monospace"), ".AppleSystemUIFontMonospaced");
    let mono = FontStack::read(declarations().token("ui-mono-font")).unwrap();
    assert_eq!(mono.families()[0].to_string(), declared("ui-monospace"));
    assert_eq!(
        chosen(&mono, &["SF Mono", "Menlo"]).0,
        declared("ui-monospace")
    );
    for generic in ["monospace", "system-ui", "sans-serif", "ui-serif", "serif"] {
        let stack = FontStack::read(generic).unwrap();
        assert_eq!(stack.families()[0].to_string(), declared(generic), "{generic}");
    }
}

/// A stack of which the text system holds no family takes its first family, which the text system of GPUI replaces with its own
/// fallback stack and logs.
#[test]
fn a_font_stack_without_a_held_family_takes_its_first_family() {
    let stack = FontStack::read("D2Coding,'Fira Code'").unwrap();
    assert_eq!(chosen(&stack, &[]), ("D2Coding".to_string(), Vec::new()));
}

/// A generic family that neither `genericFonts` for the platform nor GPUI resolves and a stack that is no CSS font-family list are
/// refused with the stack.
#[test]
fn a_font_stack_that_gpui_cannot_resolve_is_refused() {
    match generic("serif") {
        Some(serif) => assert_eq!(
            FontStack::read("Georgia,serif").unwrap().families(),
            [SharedString::from("Georgia"), SharedString::from(serif)]
        ),
        None => assert_eq!(
            FontStack::read("Georgia,serif").unwrap_err(),
            "the font stack \"Georgia,serif\" names the generic family serif, which neither genericFonts for this platform nor GPUI resolves"
        ),
    }
    assert_eq!(
        FontStack::read("'Fira Code").unwrap_err(),
        "the font stack \"'Fira Code\" is no CSS font-family list: unexpected end of stream"
    );
    assert_eq!(
        FontStack::read("").unwrap_err(),
        "the font stack \"\" names no family"
    );
}

/// An element takes the family and the fallbacks of a stack only on a thread whose text system families were read, so a component
/// never draws a stack that no text system resolved.
#[test]
fn a_stack_font_before_the_families_are_read_is_refused() {
    let stack = FontStack::read("monospace").unwrap();
    let error = std::thread::spawn(move || {
        div().stack_font(&stack);
    })
    .join()
    .unwrap_err();
    assert_eq!(
        error.downcast_ref::<&str>().copied(),
        Some(
            "the font families of the text system were not read on this thread: read_font_families runs before a component draws"
        )
    );
}

/// The text of the tooltip of the tests of the Tooltip component.
const TIP: &str = "카드 도구";

/// tooltip returns the origin of each visible tooltip of the text text that the last drawn frame of the window painted.
fn tooltip(cx: &mut VisualTestContext, text: &str) -> Vec<Point<Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .filter(|snapshot| snapshot.text() == text && snapshot.visible())
            .map(|snapshot| snapshot.bounds().origin)
            .collect()
    })
}

/// rest moves the pointer to at and lets the delay of a tooltip, 500 ms, pass.
fn rest(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(500));
}

/// An element with a tooltip shows the tooltip after the pointer rested on it for 500 ms, with its top left corner one point right
/// of and below the pointer, and hides it when the pointer leaves, on a press and on a key press, as the platform tooltip of a
/// `title` of the page workbench does ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[gpui_kit::test]
fn a_tooltip_shows_at_the_pointer_after_the_delay_and_hides_on_leave_press_and_key(
    app: &mut TestAppContext,
) {
    let look = Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    };
    let (_, _, cx) = window::draw(app, (0, 300.), move |_, _| {
        vec![
            div()
                .id("tipped")
                .w(px(80.))
                .h(px(20.))
                .tipped(TIP, look)
                .into_any_element(),
        ]
    });
    let at = point(px(30.), px(10.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(499));
    assert_eq!(tooltip(cx, TIP), [], "no tooltip before the delay");
    cx.executor().advance_clock(Duration::from_millis(1));
    assert_eq!(
        tooltip(cx, TIP),
        [tooltip_place::text_at(at, &look)],
        "the tooltip stands one point right of and below the pointer after the delay"
    );
    cx.simulate_mouse_move(point(px(200.), px(100.)), None, Modifiers::none());
    assert_eq!(
        tooltip(cx, TIP),
        [],
        "the tooltip hides when the pointer leaves"
    );

    rest(cx, at);
    assert_eq!(tooltip(cx, TIP).len(), 1, "the tooltip shows again");
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    assert_eq!(tooltip(cx, TIP), [], "the tooltip hides on a press");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());

    rest(cx, point(px(32.), px(10.)));
    assert_eq!(
        tooltip(cx, TIP).len(),
        1,
        "the tooltip shows after the press"
    );
    cx.simulate_keystrokes("a");
    assert_eq!(tooltip(cx, TIP), [], "the tooltip hides on a key press");
    cx.executor().advance_clock(Duration::from_millis(1000));
    assert_eq!(
        tooltip(cx, TIP),
        [],
        "the tooltip stays hidden until the pointer moves"
    );
    rest(cx, point(px(33.), px(10.)));
    assert_eq!(
        tooltip(cx, TIP),
        [tooltip_place::text_at(point(px(33.), px(10.)), &look)],
        "the tooltip shows again after the pointer moved and the delay passed"
    );
}

/// The tooltip draws the frame of the popover of the design around its text: the border of the theme width, the padding u-2
/// above and below and u-4 at the sides, and the text at the small text size with the line height line-height-tight.
#[gpui_kit::test]
fn a_tooltip_draws_its_text_inside_the_frame_of_the_popover(app: &mut TestAppContext) {
    let look = Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    };
    let (_, _, cx) = window::draw(app, (0, 300.), move |_, _| {
        vec![
            div()
                .id("tipped")
                .w(px(80.))
                .h(px(20.))
                .tipped("first line\nsecond line", look)
                .into_any_element(),
        ]
    });
    let at = point(px(30.), px(10.));
    rest(cx, at);
    let boxes = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .filter(|snapshot| snapshot.text() == "first line\nsecond line")
            .map(|snapshot| (snapshot.bounds().origin, snapshot.bounds().size.height))
            .collect::<Vec<_>>()
    });
    // The text is the child of TooltipFrame of menu.json (F1987-70.10): its box holds the two lines, and the border bw and the
    // padding u-4 at the sides and u-2 above put it inside the frame.
    let d = declarations();
    let line = f32::from(look.text("text-small-at-base")) * d.number("line-height-tight");
    assert_eq!(
        boxes,
        [(tooltip_place::text_at(at, &look), px(2. * line))],
        "the tooltip holds two lines of text inside its padding and border"
    );
}

/// The one focus of a generated part is the shared case (`docs/spec/cases/part-focus.json`,
/// [components from one spec](../../../docs/spec/host-parity.md#components-from-one-spec)): the generator writes the page rules from
/// the same file and the mygo workbench runs it, so the three hosts read one edge, one ring and one width. The ring is the shadow
/// under the edge, so the edge is drawn last.
#[test]
// contract: part-focus.every-case
fn the_focus_of_a_part_is_the_shared_case() {
    let focus = case_file("part-focus.json");
    let root = workbench();
    let theme = &root["themes"][0];
    let palette = Palette::declared(theme["name"].as_str().unwrap(), "dark").unwrap();
    let look = FrameLook {
        palette,
        size: 13.,
        frame: 1.,
    };
    let token = |key: &str| {
        let name = focus[key].as_str().unwrap();
        Hsla::from(
            hex(theme["dark"][name].as_str().unwrap())
                .unwrap_or_else(|error| panic!("{name}: {error}")),
        )
    };
    assert_eq!(
        focus["edgeWidth"], "bw",
        "the edge is the line width of the theme"
    );
    let edge = look.palette.bw;
    let width = declarations().length(focus["width"].as_str().unwrap());
    let drawn = part_focus(&look)
        .into_iter()
        .map(|shadow| {
            (
                shadow.color,
                shadow.spread_radius,
                shadow.offset,
                shadow.blur_radius,
                shadow.inset,
            )
        })
        .collect::<Vec<_>>();
    let flat = |color, spread| (color, spread, point(px(0.), px(0.)), px(0.), false);
    assert_eq!(
        drawn,
        [flat(token("ring"), edge + width), flat(token("edge"), edge)],
        "the ring outside the edge and the edge around the box"
    );
}

/// A part of the frame draws each step at the frame factor, and a part without the frame draws it with the frame look at the factor 1,
/// whatever look its caller passes, as the case `docs/spec/cases/part-frame.json` gives a step of each at a frame factor that is not 1.
#[test]
// contract: part-frame.every-case
fn a_part_without_the_frame_draws_each_step_at_no_frame_factor() {
    let cases = case_file("part-frame.json");
    for case in cases["cases"]
        .as_array()
        .expect("the cases of part-frame.json")
    {
        let number = |key: &str| case[key].as_f64().expect("a number of the case") as f32;
        let mut palette = Palette::declared("midnight", "dark").unwrap();
        palette.r = px(number("radius"));
        let look = FrameLook {
            palette,
            size: number("size"),
            frame: number("frame"),
        };
        let step = case["step"].as_str().expect("the step of the case");
        assert_eq!(look.step(step), px(number("framed")), "{case}");
        assert_eq!(look.unframed().step(step), px(number("unframed")), "{case}");
        assert_eq!(look.unframed().frame, 1., "{case}");
    }
}

/// line_width returns the drawn width of the lines of the SVG document of an icon at the drawn size size: the stroke width of its root
/// times the size over the width of its view box, or not a number when the document names neither.
fn line_width(document: &str, size: f32) -> f32 {
    let field = |name: &str| {
        document
            .split(&format!("{name}=\""))
            .nth(1)
            .and_then(|rest| rest.split('"').next())
    };
    let width = field("viewBox")
        .and_then(|view_box| view_box.split(' ').nth(2))
        .and_then(|width| width.parse::<f32>().ok())
        .unwrap_or(f32::NAN);
    let stroke = field("stroke-width")
        .and_then(|stroke| stroke.parse::<f32>().ok())
        .unwrap_or(f32::NAN);
    stroke * size / width
}

/// Each place that draws an icon names a stroke of `iconStrokes`, and the box and the shape come from the declared icon, so the drawn
/// width of the lines, the stroke times the drawn size over the width of the box, stays the width that the place drew with the chrome
/// metrics `act-stroke`, `icon-stroke`, `activity-stroke` and the stroke of the design icons before (F1987-6.9).
#[test]
fn each_place_draws_its_icon_at_the_width_of_its_named_stroke() {
    let declared = declarations();
    let length = |name: &str| f32::from(declared.length(name));
    for (place, name, stroke, head, size, width) in [
        (
            "a switch of the title bar",
            "panel-left",
            "act",
            false,
            length("act-icon"),
            1.5 * 16. / 24.,
        ),
        (
            "the gear of the settings chip",
            "settings",
            "act",
            false,
            length("act-icon"),
            1.5 * 16. / 24.,
        ),
        (
            "a tool of a card head",
            "card-split-x",
            "icon",
            true,
            length("card-icon"),
            1.3 * 14. / 16.,
        ),
        (
            "an activity, per em of its name",
            "activity-running",
            "activity",
            false,
            1.2,
            1.6 * 1.2 / 16.,
        ),
        (
            "a notice",
            "notice-info",
            "icon",
            false,
            length("notice-glyph"),
            1.3 * 12. / 24.,
        ),
        (
            "a row of the project home",
            "pin",
            "home",
            false,
            length("act-icon"),
            1.6 * 16. / 16.,
        ),
        (
            "the settings menu",
            "settings-look",
            "design",
            false,
            length("set-menu-icon"),
            1.6 * 16. / 16.,
        ),
        (
            "an item of the picker, per point of its size",
            "card-split-x",
            "icon",
            false,
            1.,
            1.3 / 16.,
        ),
    ] {
        let document = if head {
            head_icon_document(name, stroke)
        } else {
            icon_document(name, stroke)
        };
        let got = line_width(&document, size);
        assert!(
            (got - width).abs() < 1e-5,
            "{place} draws {name} at the line width {got}, not {width}: {document}"
        );
    }
}

/// The width of a named stroke is the declared value of `iconStrokes`, and the box and the paint of a document follow the box and the
/// shape of the declared icon: a filled icon has no stroke and an image keeps its own colors. The chrome metrics of the strokes and of
/// the box of the logo are no longer declared.
#[test]
fn an_icon_document_follows_the_named_stroke_and_the_declared_box_and_shape() {
    let declared = declarations();
    for (name, value) in [
        ("act", "1.5"),
        ("icon", "1.3"),
        ("activity", "1.6"),
        ("home", "1.6"),
        ("design", "1.6"),
    ] {
        assert_eq!(declared.icon_stroke(name), value, "{name}");
    }
    let workbench: Value = serde_json::from_str(include_str!("../src/workbench.json"))
        .expect("workbench.json is JSON");
    let chrome = &workbench["chrome"];
    for name in [
        "act-stroke",
        "icon-stroke",
        "activity-stroke",
        "home-icon-stroke",
        "brand-logo-box",
    ] {
        assert!(
            chrome.get(name).is_none(),
            "the chrome metric {name} is still declared"
        );
    }
    let more = head_icon_document("card-more", "icon");
    assert!(
        more.contains(r#"viewBox="0 0 16 16""#)
            && more.contains(r#"fill="currentColor" stroke="none""#)
            && !more.contains("stroke-width"),
        "the filled card-more is {more}"
    );
    let logo = icon_document("brand-logo", "");
    let root = logo.split('>').next().unwrap_or_default();
    assert!(
        root.contains(r#"viewBox="0 0 323 80""#)
            && !root.contains("stroke")
            && !root.contains("fill"),
        "the root of the image brand-logo is {root}"
    );
}

/// Every opacity that a component spec names resolves: an alpha step of the scale or a chrome number, such as set-disabled-opacity
/// of a disabled Button, without an error ([the scale](../../../docs/spec/host-parity.md#the-scale)).
#[test]
fn every_opacity_of_the_component_specs_resolves() {
    fn walk(value: &Value, names: &mut HashSet<String>) {
        match value {
            Value::Array(values) => values.iter().for_each(|inner| walk(inner, names)),
            Value::Object(members) => {
                for (key, inner) in members {
                    if let (true, Some(name)) = (key == "opacity", inner.as_str()) {
                        names.insert(name.to_string());
                    }
                    walk(inner, names);
                }
            }
            _ => {}
        }
    }
    let folder = format!("{}/../../docs/spec/components", env!("CARGO_MANIFEST_DIR"));
    let mut names = HashSet::new();
    for entry in std::fs::read_dir(&folder).expect("the component specs") {
        let text = std::fs::read_to_string(entry.expect("a spec").path()).expect("a spec text");
        walk(
            &serde_json::from_str(&text).expect("a spec of JSON"),
            &mut names,
        );
    }
    assert!(!names.is_empty(), "the specs name opacities");
    let look = FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    };
    for name in &names {
        let opacity = look.opacity(name);
        assert!(
            opacity > 0. && opacity <= 1.,
            "the opacity {name} is {opacity}"
        );
    }
    assert_eq!(take_draw_errors(), Vec::<String>::new());
    assert_eq!(look.opacity("set-disabled-opacity"), 0.45);
}

/// An opacity that names no step and no chrome number draws opaque and queues its error once, which the shell records, so the frame
/// goes on.
#[test]
fn a_missing_opacity_draws_opaque_and_queues_its_error_once() {
    let look = FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    };
    assert_eq!(look.opacity("no-such-opacity"), 1.);
    assert_eq!(look.opacity("alpha-99"), 1.);
    assert_eq!(look.opacity("no-such-opacity"), 1.);
    assert_eq!(
        take_draw_errors(),
        [
            "the opacity no-such-opacity is no alpha step of the scale and no chrome number",
            "the opacity alpha-99 is no alpha step of the scale and no chrome number",
        ]
    );
}
