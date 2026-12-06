//! Tests of the application menu of macOS: the conversion of a menu key into the key equivalent and the modifier bits of the
//! native menu (`framework_menu.h`), which the native library turns into the modifier flags of AppKit.
#![cfg(target_os = "macos")]

use soksak_host_gpuikit::platform::{
    MENU_COMMAND, MENU_CONTROL, MENU_OPTION, MENU_SHIFT, key_equivalent,
};

// contract: gpuikit.menu.key-equivalent-carries-each-modifier
#[test]
fn each_modifier_of_a_menu_key_is_its_bit_of_the_native_menu() {
    assert_eq!(
        key_equivalent("cmd+,").unwrap(),
        (",".to_string(), MENU_COMMAND)
    );
    assert_eq!(
        key_equivalent("shift+cmd+n").unwrap(),
        ("n".to_string(), MENU_COMMAND | MENU_SHIFT)
    );
    assert_eq!(
        key_equivalent("ctrl+cmd+f").unwrap().1,
        MENU_COMMAND | MENU_CONTROL
    );
    assert_eq!(
        key_equivalent("opt+cmd+w").unwrap().1,
        MENU_COMMAND | MENU_OPTION
    );
    assert!(key_equivalent("meta+w").is_err());
}
