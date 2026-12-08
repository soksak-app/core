// An absolute path of an operating system is judged by one text rule that accepts the absolute form of every system that a host runs
// on, because the readers of the page cannot read the system of the host (docs/spec/hosts.md#absolute-paths). The cases are those of
// packages/plugin-api/test/absolute-path.test.mjs.

use serde_json::Value;

use super::is_absolute_path;
use crate::manifest::is_setting_folder;

const ABSOLUTE: [&str; 8] = [
    "/",
    "/home/a/plugins/alpha/1.0.0",
    "/\\",
    "C:\\",
    "C:\\Users\\a\\plugins\\alpha\\1.0.0",
    "d:/work",
    "\\\\server\\share\\plugins",
    "\\\\?\\C:\\Users\\a\\plugins",
];

const NOT_ABSOLUTE: [&str; 14] = [
    "",
    "plugins/alpha/1.0.0",
    "plugins\\alpha",
    "./alpha",
    "~/alpha",
    "C:",
    "C:plugins",
    "//server/share",
    "/C:/x",
    "\\\\",
    "\\\\\\server",
    "\\alpha",
    "/a\0b",
    "C:\\a\0b",
];

// contract: cli.paths.absolute-path-of-either-system
#[test]
fn an_absolute_path_is_the_absolute_form_of_a_posix_system_or_of_windows() {
    for path in ABSOLUTE {
        assert!(is_absolute_path(path), "{path:?} was refused");
    }
    for path in NOT_ABSOLUTE {
        assert!(!is_absolute_path(path), "{path:?} was accepted");
    }
}

// contract: cli.paths.folder-setting-is-absolute-or-under-the-home
#[test]
fn a_folder_setting_value_is_an_absolute_path_of_either_system_or_starts_with_the_home() {
    for value in ABSOLUTE.into_iter().chain(["~/Work"]) {
        assert!(
            is_setting_folder(Some(&Value::from(value))),
            "{value:?} was refused"
        );
    }
    let long = format!("C:\\{}", "a".repeat(2046));
    let refused = NOT_ABSOLUTE
        .into_iter()
        .filter(|path| *path != "~/alpha")
        .chain(["~\\Work", long.as_str()]);
    for value in refused {
        assert!(
            !is_setting_folder(Some(&Value::from(value))),
            "{value:?} was accepted"
        );
    }
}
