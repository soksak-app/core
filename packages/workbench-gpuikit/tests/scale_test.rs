//! The scale of workbench.json gives the steps that the generated components read through `step` and `weight` of the frame look, the
//! same steps as scaleOf of packages/workbench/scale.js ([the scale](../../../docs/spec/host-parity.md#the-scale)).

use gpui_kit::{FontWeight, px};
use soksak_workbench_gpuikit::{
    components::{FrameLook, Palette},
    declarations::declarations,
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
        ("mix-1", 8.),
        ("mix-2", 15.),
        ("mix-3", 25.),
        ("mix-4", 40.),
        ("mix-5", 55.),
        ("alpha-1", 0.25),
        ("alpha-2", 0.45),
        ("alpha-3", 0.7),
        ("weight-regular", 400.),
        ("weight-strong", 600.),
        ("ratio-sidebar-edge", 0.3),
        ("ratio-activity-icon", 1.2),
        ("ratio-activity-gap", 0.5),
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
