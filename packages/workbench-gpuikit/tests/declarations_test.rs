//! The declarations that the workbench embeds are the copies of the declaration files, which `make check-exposure` holds equal to their
//! source ([workbench conformance](../../../docs/spec/host-parity.md#workbench-conformance), rule 1).

use gpui_kit::px;
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    components::{FrameLook, Palette, take_draw_errors},
    declarations::{Declarations, ICON_SHAPES, declarations, rgba},
};

/// A declared icon holds its SVG elements, the box of their coordinates and its shape, which belong to the coordinates of the icon and
/// not to a place that draws it (F1987-6.9): the Lucide icons of the chrome are on the box 24, the design icons on 16, the arrows of a
/// select on 7.5 by 10 and the logo on its own box, and the tool menu of a card head fills its dots.
#[test]
fn each_declared_icon_names_its_elements_its_box_and_its_shape() {
    let declared = declarations();
    for (name, view_box, shape) in [
        ("panel-left", "0 0 24 24", "stroke"),
        ("settings", "0 0 24 24", "stroke"),
        ("settings-look", "0 0 16 16", "stroke"),
        ("activity-running", "0 0 16 16", "stroke"),
        ("card-more", "0 0 16 16", "fill"),
        ("brand-logo", "0 0 323 80", "image"),
    ] {
        let icon = declared.declared_icon(name);
        assert_eq!((icon.view_box, icon.shape), (view_box, shape), "{name}");
        assert_eq!(icon.svg, declared.icon(name), "{name}");
        assert!(icon.svg.starts_with('<'), "{name}");
    }
    for name in declared.icon_names() {
        let icon = declared.declared_icon(name);
        let numbers: Vec<f32> = icon
            .view_box
            .split(' ')
            .filter_map(|number| number.parse().ok())
            .collect();
        assert_eq!(numbers.len(), 4, "the box of {name} is {:?}", icon.view_box);
        assert!(
            ICON_SHAPES.contains(&icon.shape),
            "the shape of {name} is {:?}",
            icon.shape
        );
    }
}

/// The declarations name the entries of the workbench, the first row of the shortcut table and the chrome metrics.
#[test]
fn the_declarations_name_the_entries_of_the_workbench() {
    let declared = declarations();
    assert!(declared.is_status("core.layout"));
    assert!(declared.is_command("core.space.add"));
    assert!(declared.is_element("core.chrome.left"));
    assert!(!declared.is_element("core.absent"));
    assert!(declared.is_many("core.tab.reload"));
    assert!(!declared.is_many("core.home.add"));
    assert_eq!(declared.shortcuts()[0].key, "cmd+h");
    assert!(declared.length("head-h") > px(0.));
    assert_eq!(
        declared.font_stack("mono-system"),
        "ui-monospace,SFMono-Regular,Menlo,monospace"
    );
}

/// A value that a component reads and the declaration does not hold, or holds in another form, never stops the frame: each read falls
/// back to its neutral value (length, step and number 0, color transparent, text empty, opacity 1) and queues its error once, which the
/// shell records ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[test]
fn a_lookup_miss_falls_back_to_its_neutral_value_and_queues_its_error_once() {
    let d = declarations();
    take_draw_errors();
    assert_eq!(d.token("none"), "");
    assert_eq!(d.length("none"), px(0.));
    assert_eq!(d.length("set-card-max-h"), px(0.));
    assert_eq!(d.number("none"), 0.);
    assert_eq!(d.share("none"), 0.);
    assert_eq!(d.lengths("none"), [px(0.); 4]);
    assert_eq!(d.rgba("none"), 0);
    assert_eq!(d.length("none"), px(0.));
    let errors = take_draw_errors();
    for expected in [
        "workbench.json declares no chrome token none",
        "workbench.json: chrome token set-card-max-h is \"74vh\", not a length in px",
    ] {
        assert!(
            errors.iter().any(|error| error == expected),
            "{errors:?} lacks {expected}"
        );
    }
    let unique: std::collections::HashSet<&String> = errors.iter().collect();
    assert_eq!(
        unique.len(),
        errors.len(),
        "each error is queued once: {errors:?}"
    );
}

/// A step that the scale does not hold draws 0 and queues its error once.
#[test]
fn a_missing_scale_step_draws_zero_and_queues_its_error_once() {
    let look = FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    };
    take_draw_errors();
    assert_eq!(look.step("u-999"), px(0.));
    assert_eq!(look.step("u-999"), px(0.));
    assert_eq!(take_draw_errors(), ["the scale has no step u-999"]);
}

/// The declarations of the workbench with the chrome token name set to value, as a build whose workbench.json declares it. No declared
/// token is a box: a padding names one length for each side (F1987-33.04), so a case of a box sets its own token.
fn with_chrome(name: &str, value: &str) -> Declarations {
    let mut workbench: Value =
        serde_json::from_str(include_str!("../src/workbench.json")).expect("workbench.json");
    workbench["chrome"][name] = json!(value);
    Declarations::parse(
        include_str!("../src/exposure.json"),
        include_str!("../src/shortcuts.json"),
        &workbench.to_string(),
    )
    .expect("the declarations with the token")
}

/// A box of one to four lengths gives its four edges in the order of CSS.
#[test]
fn a_box_gives_its_four_edges() {
    for (value, expected) in [
        ("10px", [10., 10., 10., 10.]),
        ("0 5px", [0., 5., 0., 5.]),
        ("10px 12px 14px", [10., 12., 14., 12.]),
        ("9px 10px 10px 14px", [9., 10., 10., 14.]),
    ] {
        let declared = with_chrome("sample-box", value);
        assert_eq!(declared.lengths("sample-box").map(f32::from), expected, "{value}");
    }
}

/// A box takes a length of zero without its unit, as CSS takes it: `0 12px 10px 14px`.
#[test]
fn a_box_takes_a_zero_without_its_unit() {
    let declared = with_chrome("sample-box", "0 12px 10px 14px");
    assert_eq!(declared.token("sample-box"), "0 12px 10px 14px");
    assert_eq!(
        declared.lengths("sample-box"),
        [px(0.), px(12.), px(10.), px(14.)]
    );
}

/// A shadow straight down has no offset across, and a shadow that declares one has it.
#[test]
fn a_shadow_takes_its_offset_across_only_when_it_declares_one() {
    let declared = declarations();
    let down = declared.shadow("notice-shadow", false);
    assert_eq!(down.x, px(0.));
    assert_eq!(down.y, declared.length("notice-shadow-y"));
    assert_eq!(down.blur, declared.length("notice-shadow-blur"));
    assert_eq!(down.alpha, declared.number("notice-shadow-alpha"));
    assert_eq!(
        declared.shadow("notice-drawer-shadow", true).x,
        declared.length("notice-drawer-shadow-x")
    );
}

/// exposure returns an exposure declaration that holds the entries that a surface document registers and the commands commands.
fn exposure(commands: Vec<Value>) -> Value {
    let named = |name: &str| json!({"name": name});
    let command = |name: &str| json!({"name": name, "params": {}});
    let mut declared = vec![command("core.surface.hit"), command("core.surface.clock")];
    declared.extend(commands);
    let elements = [
        "core.modal.place", "core.modal.places", "core.modal.close", "core.layer.chip", "core.layer.move", "core.layer.resize",
        "core.layer.home", "core.layer.hide", "core.layer.off", "core.tab.overlay",
    ]
    .map(named);
    json!({"exposes": {
        "status": [named("core.surface.document"), named("core.surface.input")],
        "commands": declared,
        "element": elements,
    }})
}

/// A declaration file without a part is refused with the file and the part, and an exposure declaration without an entry that a
/// surface document registers is refused with the entry
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
#[test]
fn a_declaration_without_a_part_is_refused_with_the_file_and_the_part() {
    let exposure_parts = exposure(Vec::new())["exposes"].clone();
    let exposure = &exposure(Vec::new()).to_string();
    let shortcuts = r#"{"shortcuts": []}"#;
    let refused = |exposure: &str, shortcuts: &str, workbench: &str| {
        Declarations::parse(exposure, shortcuts, workbench)
            .err()
            .unwrap()
    };
    // The parts of workbench.json in the order that the reader takes them: the file of the workbench without one of them is refused
    // with that part, and a part of another form with its form.
    let declared = |workbench: &Value| {
        Declarations::parse(
            include_str!("../src/exposure.json"),
            include_str!("../src/shortcuts.json"),
            &workbench.to_string(),
        )
        .err()
    };
    let workbench: Value =
        serde_json::from_str(include_str!("../src/workbench.json")).expect("workbench.json");
    assert_eq!(declared(&workbench), None);
    for part in [
        "fonts",
        "themeTokens",
        "chrome",
        "scale",
        "themes",
        "icons",
        "iconStrokes",
        "cardTools",
        "activities",
        "settings",
        "menuLanguages",
        "settingsPages",
        "settingsMenu",
        "categoryLabels",
    ] {
        let mut without = workbench.clone();
        without
            .as_object_mut()
            .expect("workbench.json is an object")
            .remove(part)
            .unwrap_or_else(|| panic!("workbench.json declares {part}"));
        assert_eq!(
            declared(&without),
            Some(format!("workbench.json declares no {part}"))
        );
    }
    let mut listed = workbench.clone();
    listed["chrome"] = json!([]);
    assert_eq!(
        declared(&listed),
        Some("workbench.json: chrome is [], not an object".to_string())
    );
    assert_eq!(
        refused(
            &json!({"exposes": {
                "status": exposure_parts["status"], "commands": exposure_parts["commands"],
            }})
            .to_string(),
            shortcuts,
            "{}"
        ),
        "exposure.json declares no element"
    );
    assert_eq!(
        refused(
            &json!({"exposes": {
                "status": [{"name": "core.surface.input"}], "commands": [], "element": [],
            }})
            .to_string(),
            shortcuts,
            "{}"
        ),
        "exposure.json declares no status core.surface.document, which a surface document registers"
    );
    assert_eq!(
        refused(
            r#"{"exposes": {"status": [], "commands": [], "element": [{"name": "a"}, {"name": "a"}]}}"#,
            shortcuts,
            "{}"
        ),
        "exposure.json declares element a twice"
    );
    assert_eq!(
        refused(exposure, r#"{"shortcuts": [{"key": "cmd+h"}]}"#, "{}"),
        "shortcuts.json: an entry of shortcuts has no owner: {\"key\":\"cmd+h\"}"
    );
}

/// A color is `#rrggbb` or `#rrggbbaa`, and any other text is refused with that text.
#[test]
fn a_color_that_is_not_hexadecimal_is_refused() {
    assert_eq!(rgba("#1e1e1e"), Ok(0x1e1e1eff));
    assert_eq!(rgba("#4a50d02b"), Ok(0x4a50d02b));
    assert_eq!(
        rgba("1e1e1e"),
        Err("\"1e1e1e\" is not a color #rrggbb or #rrggbbaa".to_string())
    );
}

/// Each case of docs/spec/cases/command-params.json gives the refusal of the params of its command by the schema of the case before
/// the command runs, or none: the workbench refuses each run of a command with the refusal of its declared params schema
/// ([command parameters](../../../docs/spec/exposure.md#command-parameters)).
// contract: exposure.command-params.checked-before-the-run
#[test]
// contract: command-params.every-case
fn the_params_of_each_case_are_refused_with_the_text_of_the_case() {
    let read = |path: &str| {
        std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|error| panic!("{path}: {error}"))
    };
    let file: Value = serde_json::from_str(&read("../../docs/spec/cases/command-params.json"))
        .expect("command-params.json is JSON");
    let cases = file["cases"].as_array().expect("cases is a list");
    assert!(
        cases.len() >= 8,
        "command-params.json holds {} cases, fewer than eight",
        cases.len()
    );
    let (shortcuts, workbench) = (read("src/shortcuts.json"), read("src/workbench.json"));
    let mut failures = Vec::new();
    for case in cases {
        let exposure = exposure(vec![json!({
            "name": case["command"], "description": "Runs.", "params": case["schema"], "result": {"type": "null"},
        })]);
        let declared = Declarations::parse(&exposure.to_string(), &shortcuts, &workbench)
            .expect("the declarations of the case");
        let command = case["command"].as_str().expect("a case has a command");
        let got = declared.params_refusal(command, &case["params"]);
        let want = case["error"].as_str().map(str::to_string);
        if got != want {
            failures.push(format!(
                "{}: refused with {got:?}, want {want:?}",
                case["name"]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Params that are no object and a command that the declaration does not hold are refused with the texts of the page.
#[test]
fn params_that_are_no_object_and_an_undeclared_command_are_refused() {
    let declared = declarations();
    assert_eq!(
        declared.params_refusal("core.home.search", &Value::Null),
        Some("command.run for core.home.search requires params".to_string())
    );
    assert_eq!(
        declared.params_refusal("core.absent", &json!({})),
        Some("command core.absent is not registered".to_string())
    );
    assert_eq!(
        declared.params_refusal("core.home.search", &json!({"query": "a"})),
        None
    );
}

/// The font, icon, card tool, activity and settings reads never stop a frame either: a name that the declarations do not hold falls
/// back to its neutral value (the generic family system-ui, a blank icon on the box 0 0 16 16 with the stroke width 1, an empty text,
/// no default, no switch, no range) and queues its error once
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[test]
fn a_font_icon_tool_or_setting_miss_falls_back_and_queues_its_error_once() {
    let d = declarations();
    take_draw_errors();
    assert_eq!(d.font_stack("none"), "system-ui");
    let icon = d.declared_icon("none");
    assert_eq!(
        (icon.svg, icon.view_box, icon.shape),
        ("", "0 0 16 16", "stroke")
    );
    assert_eq!(d.icon_stroke("none"), "1");
    assert_eq!(d.card_tool("none"), "");
    assert_eq!(d.activity_name("none"), "");
    assert_eq!(d.default("none"), &Value::Null);
    assert_eq!(d.font_stack("none"), "system-ui");
    let errors = take_draw_errors();
    for expected in [
        "workbench.json declares no font none",
        "workbench.json declares no icon none",
        "workbench.json declares no icon stroke none",
        "workbench.json declares no cardTools none",
        "workbench.json declares no activities none",
        "workbench.json declares no default of the setting none",
    ] {
        assert!(
            errors.iter().any(|error| error == expected),
            "{errors:?} lacks {expected}"
        );
    }
    let unique: std::collections::HashSet<&String> = errors.iter().collect();
    assert_eq!(
        unique.len(),
        errors.len(),
        "each error is queued once: {errors:?}"
    );
}

/// A font stack that names no family falls back to system-ui and queues its error once.
#[test]
fn a_font_stack_without_a_family_falls_back_to_system_ui() {
    take_draw_errors();
    assert_eq!(
        soksak_workbench_gpuikit::components::FontStack::declared(""),
        soksak_workbench_gpuikit::components::FontStack::read("system-ui").unwrap()
    );
    assert_eq!(take_draw_errors().len(), 1);
}

/// A stored theme that no declaration holds draws the look of the declared defaults and queues its error once.
#[test]
fn a_stored_theme_that_is_not_declared_draws_the_default_look() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = soksak_workbench_gpuikit::shell::Model::declared("main", &environment, &[])
        .expect("the model");
    model.common.insert("theme".into(), json!("no-such-theme"));
    model.common.insert("mode".into(), json!("dark"));
    take_draw_errors();
    assert_eq!(
        model.drawn_look(),
        Some(soksak_workbench_gpuikit::shell::default_look())
    );
    assert_eq!(take_draw_errors().len(), 1);
}

/// A stored mode of another form draws the default look too.
#[test]
fn a_stored_mode_of_another_form_draws_the_default_look() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = soksak_workbench_gpuikit::shell::Model::declared("main", &environment, &[])
        .expect("the model");
    model.common.insert("mode".into(), json!(5));
    take_draw_errors();
    assert_eq!(
        model.drawn_look(),
        Some(soksak_workbench_gpuikit::shell::default_look())
    );
    assert_eq!(take_draw_errors().len(), 1);
}

/// A card badge or activity of a name that no tone or activity has draws neutral or muted.
#[test]
fn an_unknown_badge_tone_or_activity_draws_neutral() {
    let palette =
        soksak_workbench_gpuikit::components::Palette::declared("midnight", "dark").unwrap();
    take_draw_errors();
    assert_eq!(
        soksak_workbench_gpuikit::card_badge::tone("purple"),
        soksak_workbench_gpuikit::components_controls::Tone::Neutral
    );
    // The activity icon is activityIcon of docs/spec/components/status.json: an activity that it does not hold draws as idle, in
    // the muted color.
    let _ = soksak_workbench_gpuikit::components_activity::ActivityIcon::new(
        &std::rc::Rc::new(soksak_workbench_gpuikit::binder::Binder::default()),
        ("core.activity.tab", "t"),
        "busy",
        "",
        px(12.),
        soksak_workbench_gpuikit::components::Look {
            palette,
            size: 13.,
        },
    );
    assert_eq!(
        take_draw_errors(),
        [
            "a card badge has no tone \"purple\"",
            "activityIcon activity busy is not one of attention, failed, running, idle"
        ]
    );
}

/// The activity mark, the logo, its shape and the picker lengths read the declarations without a stop.
#[test]
fn the_activity_mark_the_logo_and_the_picker_lengths_draw() {
    take_draw_errors();
    let (icon, _) = soksak_workbench_gpuikit::components_activity::activity_mark(gpui_kit::px(10.));
    assert!(icon > gpui_kit::px(0.));
    assert!(soksak_workbench_gpuikit::components::logo_shape() > 0.);
    let _ = soksak_workbench_gpuikit::components::Logo::new("sepia", gpui_kit::px(20.));
    assert!(!soksak_workbench_gpuikit::components_picker::picker_lengths(13., 10., 1.).is_empty());
    assert_eq!(take_draw_errors(), ["the logo has no mode sepia"]);
}

/// The sidebar order of the declarations reads, and a handler whose shell is gone queues its error once.
#[test]
fn the_sidebar_order_reads_and_a_gone_shell_queues_its_error() {
    take_draw_errors();
    assert!(!soksak_workbench_gpuikit::settings_plugins::sides().is_empty());
    soksak_workbench_gpuikit::shell::shell_gone(
        "core.test: the shell of a drawn element is gone".to_string(),
    );
    soksak_workbench_gpuikit::shell::shell_gone(
        "core.test: the shell of a drawn element is gone".to_string(),
    );
    assert_eq!(
        take_draw_errors(),
        ["core.test: the shell of a drawn element is gone"]
    );
}

/// The built-in declarations parse.
#[test]
fn the_built_in_declarations_parse_with_their_pages() {
    assert!(!declarations().settings_pages().is_empty());
}

/// A component that draws a font stack before the shell read the font families of the text system on this thread takes the stack as
/// written and queues its error once. This proves the fallback of 25.78, which was Green before this test.
#[test]
fn a_font_stack_before_the_families_are_read_draws_as_written_and_queues_once() {
    use gpui_kit::div;
    use soksak_workbench_gpuikit::components::{FontStack, StackFont};
    let stack = FontStack::read("Menlo, monospace").unwrap();
    take_draw_errors();
    let _ = div().stack_font(&stack);
    let _ = div().stack_font(&stack);
    assert_eq!(
        take_draw_errors(),
        [
            "the font families of the text system were not read on this thread: read_font_families runs before a component draws"
        ]
    );
}
