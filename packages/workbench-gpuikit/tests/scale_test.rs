//! The scale of workbench.json gives the steps that the generated components read through `step` and `weight` of the frame look, the
//! same steps as scaleOf of packages/workbench/scale.js ([the scale](../../../docs/spec/host-parity.md#the-scale)).

use gpui_kit::{FontWeight, px};
use soksak_workbench_gpuikit::{
    components::{FrameLook, Palette},
    declarations::{Declarations, declarations},
};

#[test]
fn the_steps_of_the_scale_are_the_steps_of_the_page() {
    let steps = declarations().scale_steps(13., 10.);
    let want = [
        ("u-1", 2.),
        ("u-2", 4.),
        ("u-3", 6.),
        ("u-4", 8.),
        ("u-6", 12.),
        ("u-8", 16.),
        ("u-12", 24.),
        ("u-16", 32.),
        ("u-24", 48.),
        ("u-32", 64.),
        ("r-0", 10.),
        ("r-1", 8.),
        ("r-2", 6.),
        ("r-3", 4.),
        ("r-4", 2.),
        ("size-caption", 10.5),
        ("size-small", 11.),
        ("size-control", 12.),
        ("size-base", 13.),
        ("size-lead", 14.),
        ("size-title", 15.),
        ("size-heading", 17.5),
        ("line-caption", 16.),
        ("line-small", 16.),
        ("line-control", 18.),
        ("line-base", 20.),
        ("line-lead", 22.),
        ("line-title", 22.),
        ("line-heading", 26.),
        ("line-loose-caption", 16.),
        ("line-loose-small", 17.),
        ("line-loose-control", 18.),
        ("line-loose-base", 20.),
        ("line-loose-lead", 21.),
        ("line-loose-title", 23.),
        ("line-loose-heading", 26.),
        ("mix-1", 8.),
        ("mix-2", 15.),
        ("mix-3", 25.),
        ("mix-4", 40.),
        ("mix-5", 55.),
        ("alpha-1", 0.08),
        ("alpha-2", 0.15),
        ("alpha-3", 0.25),
        ("alpha-4", 0.45),
        ("alpha-5", 0.5),
        ("alpha-6", 0.7),
        ("alpha-7", 0.35),
        ("weight-regular", 400.),
        ("weight-medium", 550.),
        ("weight-strong", 600.),
        ("ratio-sidebar-edge", 0.3),
        ("ratio-activity-icon", 1.2),
        ("ratio-activity-gap", 0.5),
        ("w-action", 56.),
        ("w-control", 264.),
        ("w-debug-card", 640.),
        ("w-launcher", 664.),
        ("w-project-column", 64.),
        ("w-menu", 208.),
        ("w-picker-min", 168.),
        ("w-picker", 264.),
        ("w-picker-grouped", 304.),
        ("w-search", 208.),
        ("w-reading", 600.),
        ("w-search-min", 200.),
        ("w-sort", 152.),
        ("w-order-select", 200.),
        ("w-account-kind", 112.),
        ("w-status-badge", 80.),
        ("w-swatch-min", 80.),
        ("w-label", 72.),
        ("w-side-name", 56.),
        ("w-step-number", 40.),
        ("w-layer-short", 84.),
        ("w-number-box", 76.),
        ("w-step", 26.),
        ("bp-row-narrow", 480.),
        ("bp-row-stack", 320.),
        ("bp-room-head", 360.),
        ("ratio-row-label", 0.45),
        ("ratio-bubble", 0.88),
    ];
    assert_eq!(steps.len(), want.len(), "{steps:?}");
    for (name, value) in want {
        assert_eq!(steps.get(name), Some(&value), "{name}");
    }
    let at16 = declarations().scale_steps(16., 4.);
    for (name, value) in [
        ("size-caption", 12.5),
        ("line-caption", 20.),
        ("size-heading", 22.),
        ("line-heading", 32.),
        ("line-loose-caption", 19.),
        ("line-loose-heading", 33.),
        ("r-1", 2.),
        ("r-2", 0.),
    ] {
        assert_eq!(
            at16.get(name),
            Some(&value),
            "at size 16 and radius 4, {name}"
        );
    }
}

#[test]
fn the_frame_look_reads_a_step_at_its_frame_factor_and_a_weight_of_the_scale() {
    let mut palette = Palette::declared("midnight", "dark").unwrap();
    palette.r = px(10.);
    let look = FrameLook {
        palette,
        size: 13.,
        frame: 1.,
    };
    assert_eq!(look.step("u-2"), px(4.));
    assert_eq!(look.step("size-caption"), px(10.5));
    assert_eq!(look.step("r-1"), px(8.));
    assert_eq!(look.weight("weight-strong"), FontWeight(600.));
    let twice = FrameLook { frame: 2., ..look };
    assert_eq!(twice.step("u-2"), px(8.));
    assert_eq!(twice.step("line-small"), px(32.));
}

/// A space step of the scale does not follow the text size or the radius, so the declarations read it by its name wherever a chrome
/// length is read.
#[test]
fn the_declarations_read_a_space_step_as_a_chrome_length() {
    assert_eq!(declarations().length("u-2"), px(4.));
    assert_eq!(declarations().number("u-6"), 12.);
}

/// A width and a breakpoint are lengths named by their role, w-<role> and bp-<role>, each a multiple of the role step of units, and the
/// rules refuse another ([the scale](../../../docs/spec/host-parity.md#the-scale)).
#[test]
fn a_role_length_of_the_scale_is_a_multiple_of_the_role_step() {
    let scale = |width: &str, breakpoint: &str| {
        let text = format!(
            r#"{{"unit":2,"space":[1],"inset":[0],"text":{{"ratio":1.08,"round":0.5,"steps":{{"base":0}}}},"line":1.45,"loose":1.5,"mix":[8],"alpha":[0.25],"weight":{{"regular":400}},"ratio":{{}},"roleStep":4,"width":{width},"breakpoint":{breakpoint}}}"#
        );
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text).unwrap()
    };
    let steps =
        Declarations::steps_of_scale(&scale(r#"{"menu":208}"#, r#"{"narrow":320}"#), 16., 4.)
            .unwrap();
    assert_eq!(steps.get("w-menu"), Some(&208.));
    assert_eq!(steps.get("bp-narrow"), Some(&320.));
    assert_eq!(
        Declarations::steps_of_scale(&scale(r#"{"menu":204}"#, "{}"), 13., 10.).unwrap_err(),
        "workbench.json: scale width menu 204 is no multiple of 8"
    );
    assert_eq!(
        Declarations::steps_of_scale(&scale("{}", r#"{"wide":482}"#), 13., 10.).unwrap_err(),
        "workbench.json: scale breakpoint wide 482 is no multiple of 8"
    );
}

/// A color of a look at a mix step is color-mix of two theme colors at the percent of the step, and at an alpha step the theme color at
/// the opacity of the step, as the page draws them ([the scale](../../../docs/spec/host-parity.md#the-scale)).
#[test]
fn a_color_at_a_mix_step_or_an_alpha_step_is_the_mix_of_the_page() {
    let look = FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 2.,
    };
    let white = gpui_kit::rgba(0xffffffff);
    let black = gpui_kit::rgba(0x000000ff);
    let mixed = look.mix(white, "mix-2", black);
    assert!(
        (mixed.r - 0.15).abs() < 1e-6 && (mixed.a - 1.).abs() < 1e-6,
        "{mixed:?}"
    );
    let faded = look.alpha(white, "alpha-3");
    assert!(
        (faded.r - 1.).abs() < 1e-6 && (faded.a - 0.25).abs() < 1e-6,
        "{faded:?}"
    );
}

/// A named ratio of the scale is a number that no frame factor multiplies: the length that it scales has the factor already.
#[test]
fn the_frame_look_reads_a_ratio_of_the_scale_without_the_frame_factor() {
    let look = FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 2.,
    };
    assert_eq!(look.ratio("ratio-activity-icon"), 1.2);
    let icon = f32::from(look.step("size-base") * look.ratio("ratio-activity-icon"));
    assert!((icon - 31.2).abs() < 1e-4, "{icon}");
}

/// A design width is a width that the design draws exactly, outside the role step, as the step of a Stepper is 26
/// (docs/design/settings-projects-plugins.html:227 .c-step); a name of both kinds and a width of no length are refused.
#[test]
fn a_design_width_of_the_scale_is_outside_the_role_step() {
    let scale = |width: &str, design: &str| {
        let text = format!(
            r#"{{"unit":2,"space":[1],"inset":[0],"text":{{"ratio":1.08,"round":0.5,"steps":{{"base":0}}}},"line":1.45,"loose":1.5,"mix":[8],"alpha":[0.25],"weight":{{"regular":400}},"ratio":{{}},"roleStep":4,"width":{width},"designWidth":{design},"breakpoint":{{}}}}"#
        );
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text).unwrap()
    };
    let steps = Declarations::steps_of_scale(&scale("{}", r#"{"step":26}"#), 16., 4.).unwrap();
    assert_eq!(steps.get("w-step"), Some(&26.));
    assert_eq!(
        Declarations::steps_of_scale(&scale(r#"{"step":24}"#, r#"{"step":26}"#), 13., 10.)
            .unwrap_err(),
        "workbench.json: scale design width step is a width of the role step too"
    );
    assert_eq!(
        Declarations::steps_of_scale(&scale("{}", r#"{"step":0}"#), 13., 10.).unwrap_err(),
        "workbench.json: scale design width step 0 is no length"
    );
    assert_eq!(
        declarations().scale_steps(13., 10.).get("w-step"),
        Some(&26.)
    );
}
