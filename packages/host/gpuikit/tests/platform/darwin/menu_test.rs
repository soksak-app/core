//! Tests of the application menu of macOS: the conversion of a menu key into the key equivalent and the modifier mask of
//! AppKit.
#![cfg(target_os = "macos")]

use objc2_app_kit::NSEventModifierFlags;
use soksak_host_gpuikit::platform::key_equivalent;

// contract: gpuikit.menu.key-equivalent-carries-each-modifier
#[test]
fn each_modifier_of_a_menu_key_is_its_flag_of_appkit() {
    assert_eq!(
        key_equivalent("cmd+,").unwrap(),
        (",".to_string(), NSEventModifierFlags::Command)
    );
    assert_eq!(
        key_equivalent("shift+cmd+n").unwrap(),
        (
            "n".to_string(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        )
    );
    assert_eq!(
        key_equivalent("ctrl+cmd+f").unwrap().1,
        NSEventModifierFlags::Command | NSEventModifierFlags::Control
    );
    assert_eq!(
        key_equivalent("opt+cmd+w").unwrap().1,
        NSEventModifierFlags::Command | NSEventModifierFlags::Option
    );
    assert!(key_equivalent("meta+w").is_err());
}
