//! The declarations that the workbench embeds are the copies of the declaration files, which `make check-exposure` holds equal to their
//! source ([workbench conformance](../../../docs/spec/host-parity.md#workbench-conformance), rule 1).

use gpui_kit::px;
use soksak_workbench_gpuikit::declarations::{Declarations, declarations, rgba};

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

/// A value that a component reads and the declaration does not hold is a defect of the build: the read stops with its name, so no
/// measure falls back to a value of the component.
#[test]
#[should_panic(expected = "workbench.json declares no chrome token none")]
fn a_chrome_token_that_is_not_declared_stops_with_its_name() {
    declarations().length("none");
}

/// A chrome token of another unit stops with its name and its text.
#[test]
#[should_panic(
    expected = "workbench.json: chrome token set-card-max-h is \"74vh\", not a length in px"
)]
fn a_chrome_token_of_another_unit_stops_with_its_name() {
    declarations().length("set-card-max-h");
}

/// A box of one to four lengths gives its four edges in the order of CSS.
#[test]
fn a_box_gives_its_four_edges() {
    let declared = declarations();
    let [top, right, bottom, left] = declared.lengths("notice-item-pad");
    let text = declared.token("notice-item-pad");
    let lengths: Vec<f32> = text
        .split_whitespace()
        .map(|length| length.trim_end_matches("px").parse().unwrap())
        .collect();
    let expected = match lengths[..] {
        [all] => [all; 4],
        [y, x] => [y, x, y, x],
        [top, x, bottom] => [top, x, bottom, x],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => panic!("notice-item-pad is {text}"),
    };
    assert_eq!([top, right, bottom, left].map(f32::from), expected);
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

/// A declaration file without a part is refused with the file and the part.
#[test]
fn a_declaration_without_a_part_is_refused_with_the_file_and_the_part() {
    let exposure = r#"{"exposes": {"status": [], "commands": [], "element": []}}"#;
    let shortcuts = r#"{"shortcuts": []}"#;
    let refused = |exposure: &str, shortcuts: &str, workbench: &str| {
        Declarations::parse(exposure, shortcuts, workbench)
            .err()
            .unwrap()
    };
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            r#"{"fonts": [], "chrome": {}, "themes": []}"#
        ),
        "workbench.json declares no icons"
    );
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            r#"{"fonts": [], "chrome": [], "themes": [], "icons": {}}"#
        ),
        "workbench.json: chrome is [], not an object"
    );
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            r#"{"fonts": [], "chrome": {}, "themes": [], "icons": {}}"#
        ),
        "workbench.json declares no cardTools"
    );
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            r#"{"fonts": [], "chrome": {}, "themes": [], "icons": {}, "cardTools": {}}"#
        ),
        "workbench.json declares no activities"
    );
    let parts = r#""fonts": [], "chrome": {}, "themes": [], "icons": {}, "cardTools": {}, "activities": {}"#;
    assert_eq!(
        refused(exposure, shortcuts, &format!("{{{parts}}}")),
        "workbench.json declares no settings"
    );
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            &format!(r#"{{{parts}, "settings": {{"defaults": {{}}}}, "settingsPages": []}}"#)
        ),
        "workbench.json declares no menuLanguages"
    );
    assert_eq!(
        refused(
            exposure,
            shortcuts,
            &format!(
                r#"{{{parts}, "settings": {{"defaults": {{}}}}, "menuLanguages": [], "settingsPages": []}}"#
            )
        ),
        "workbench.json declares no settingsMenu"
    );
    assert_eq!(
        refused(
            r#"{"exposes": {"status": [], "commands": []}}"#,
            shortcuts,
            "{}"
        ),
        "exposure.json declares no element"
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
