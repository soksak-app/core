//! The shared base of the component set: the declarations that the components read, the colors of a theme, the color mix of CSS, the
//! text color on the accent and the declared icons ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use gpui_kit::{AssetSource, Rgba, px};
use serde_json::Value;
use soksak_workbench_gpuikit::components::{
    Declared, DeclaredIcons, FrameLook, Look, accent_foreground, declared, hex, icon_on_box,
    icon_svg, logo_shape, logo_svg, mix, transparent,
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
    let path = format!("{}/../workbench/workbench.json", env!("CARGO_MANIFEST_DIR"));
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
            let palette = declared()
                .palette(name, mode)
                .unwrap_or_else(|error| panic!("{error}"));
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
        declared().palette("none", "dark").unwrap_err(),
        "workbench.json declares no theme none"
    );
    assert_eq!(
        declared().palette("midnight", "dim").unwrap_err(),
        "workbench.json: theme midnight declares no mode dim"
    );
}

#[test]
fn a_declaration_without_a_part_is_refused_with_the_part() {
    assert_eq!(
        Declared::parse(r#"{"chrome": {}, "themes": []}"#)
            .err()
            .unwrap(),
        "workbench.json declares no icons"
    );
    assert_eq!(
        Declared::parse(r#"{"chrome": [], "themes": [], "icons": {}}"#)
            .err()
            .unwrap(),
        "workbench.json: chrome is [], not an object"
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
    let d = declared();
    assert_eq!(d.length("field-h"), px(28.));
    assert_eq!(d.number("set-disabled-opacity"), 0.45);
    assert_eq!(d.number("set-btn-weight"), 500.);
    assert_eq!(d.share("chip-on-mix"), 0.22);
}

#[test]
#[should_panic(expected = "workbench.json declares no chrome token none")]
fn an_undeclared_token_stops_with_its_name() {
    declared().token("none");
}

#[test]
#[should_panic(
    expected = "workbench.json: chrome token set-disabled-opacity is \".45\", not a length in px"
)]
fn a_number_is_no_length() {
    declared().length("set-disabled-opacity");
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
    let palette = declared().palette("midnight", "dark").unwrap();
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
        icon_svg("search", "1.6")
    );
    assert!(icon_svg("search", "1.6").contains(declared().icon("search")));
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
    let palette = declared().palette("midnight", "dark").unwrap();
    let look = FrameLook {
        palette,
        size: 13.,
        frame: 1.5,
    };
    assert_eq!(look.length("space-tab-h"), px(33.));
    assert_eq!(look.text("bar-tab-at-base"), px(11.5 * 1.5));
    // A line is the whole points of the text size times line-height 1.45: 12 × 1.45 = 17.4 is a line of 17.
    assert_eq!(look.line(px(12.)), px(17.));
    // The radius of a tab is the radius 10 of the theme times r-xs-ratio .5.
    assert_eq!(palette.r, px(10.));
    assert_eq!(look.radius_small(), px(5.));
    let fail = workbench()["themes"][0]["dark"]["fail"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(rgba_hex(palette.fail), fail[..7]);
}

#[test]
fn the_icon_source_serves_an_icon_on_another_box_and_the_logo() {
    let icons = DeclaredIcons;
    let bell = icons.load("icons/24/1.5/bell.svg").unwrap().unwrap();
    assert_eq!(
        std::str::from_utf8(&bell).unwrap(),
        icon_on_box("bell", "24", "1.5")
    );
    assert!(
        icon_on_box("bell", "24", "1.5").contains(
            r#"viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5""#
        )
    );
    assert_eq!(
        icons.load("icons/24/x/bell.svg").unwrap_err().to_string(),
        "icons/24/x/bell.svg: the box side 24 or the stroke x is no number"
    );
    let logo = icons.load("logo/light.svg").unwrap().unwrap();
    let logo = std::str::from_utf8(&logo).unwrap();
    assert_eq!(logo, logo_svg("light"));
    assert!(logo.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 323 80">"#));
    assert!(!logo.contains("currentColor"));
    assert_eq!(logo_shape(), 323. / 80.);
    assert_eq!(
        icons.load("logo/dim.svg").unwrap_err().to_string(),
        "logo/dim.svg: the logo has no mode dim"
    );
}
