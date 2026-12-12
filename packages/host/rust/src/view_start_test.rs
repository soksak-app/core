//! The start values script of a view (docs/spec/native-surfaces.md#view-surfaces): the document-start script sets
//! window.sokSurface to the frozen start values that the page declared for the surface. The same cases run in the Go host.

use std::path::Path;

use serde_json::json;

use super::surface_start_script;
use crate::surfaces::{ViewStart, view_origin_directory};

/// The stored level of each class under the default policy, which the host writes as the start value levels.
fn default_levels() -> serde_json::Map<String, serde_json::Value> {
    soksak_sok::log_policy::LogPolicy::default().classes()
}

/// The start value levels of the default policy as the script writes it, the classes in the order of their names.
const DEFAULT_LEVELS: &str = r##""levels":Object.freeze({"call":"error","frame":"error","input":"error","io":"error","lifecycle":"error"})"##;

// contract: view.start-values.first-script
#[test]
fn the_start_values_script_freezes_the_start_values_for_the_first_page_script() {
    let start: ViewStart = serde_json::from_value(json!({
        "params": {"path": "a.md"},
        "origin": {"directory": "/work/one"},
        "project": {"id": "prj-one", "root": "/work/one"},
        "declarations": {"commands": []},
        "diagnostics": {"module": "ui/probe-diagnostics.js", "exposes": {}},
        "section": {"card": "c3", "id": "probe.tree", "sidebar": "c3:right"},
        "dialog": null,
    }))
    .expect("the start values have their form");
    assert_eq!(
        surface_start_script("probe-surface", &start, &default_levels(), Path::new("/data"), Path::new("/accounts/probe")).expect("the origin has its form"),
        r##"window.sokSurface = Object.freeze({"surface":"probe-surface","params":{"path":"a.md"},"origin":Object.freeze({"directory":"/work/one"}),"project":Object.freeze({"id":"prj-one","root":"/work/one"}),"declarations":Object.freeze({"commands":[]}),"diagnostics":Object.freeze({"exposes":{},"module":"ui/probe-diagnostics.js"}),"section":Object.freeze({"card":"c3","id":"probe.tree","sidebar":"c3:right"}),"dialog":null,"icon":null,"##.to_string() + DEFAULT_LEVELS + r##","dataFolder":"/data","accountsFolder":"/accounts/probe"});"##,
        "the script sets the frozen start values"
    );
}

// A start value that the surface has none of is carried as JSON null, and an origin that records no directory is {directory: null}.
// contract: view.start-values.first-script
#[test]
fn the_start_values_script_carries_absent_values_as_null() {
    let start: ViewStart = serde_json::from_value(json!({
        "origin": {"directory": null},
        "diagnostics": null,
        "section": null, "dialog": null,
    }))
    .expect("the start values have their form");
    assert_eq!(
        surface_start_script("probe-surface", &start, &default_levels(), Path::new("/data"), Path::new("/accounts/probe")).expect("the origin has its form"),
        r##"window.sokSurface = Object.freeze({"surface":"probe-surface","params":null,"origin":Object.freeze({"directory":null}),"project":null,"declarations":Object.freeze({}),"diagnostics":null,"section":null,"dialog":null,"icon":null,"##.to_string() + DEFAULT_LEVELS + r##","dataFolder":"/data","accountsFolder":"/accounts/probe"});"##,
        "the script carries the absent values as null"
    );
}

// A start value script whose section is absent is refused, after the origin and the diagnostic declaration.
// contract: view.start-values.refuses-a-missing-section
#[test]
fn the_start_values_script_refuses_a_missing_section() {
    let start: ViewStart = serde_json::from_value(json!({
        "origin": {"directory": null},
        "diagnostics": null,
    }))
    .expect("the start values have their form");
    assert_eq!(
        surface_start_script(
            "probe-surface",
            &start,
            &default_levels(),
            Path::new("/data"),
            Path::new("/accounts/probe")
        ),
        Err(r#"surface "probe-surface": view start section is missing"#.to_string()),
        "the script names the missing section"
    );
}

// A start value script whose section is neither null nor an object with exactly a non-empty id, a non-empty sidebar and a card
// that is a non-empty text or null is refused with its reason.
// contract: view.start-values.refuses-a-section-of-another-form
#[test]
fn the_start_values_script_refuses_a_section_of_another_form() {
    let text = r#"surface "probe-surface": view start section is not {id, sidebar, card}"#;
    for section in [
        json!([]),
        json!("spc-aaaaaa/left/probe.tree"),
        json!({"id": "probe.tree", "sidebar": "left"}),
        json!({"id": "", "sidebar": "left", "card": null}),
        json!({"id": "probe.tree", "sidebar": "left", "card": ""}),
        json!({"id": "probe.tree", "sidebar": "left", "card": null, "name": "Files"}),
    ] {
        let start: ViewStart = serde_json::from_value(json!({
            "origin": {"directory": null},
            "diagnostics": null,
            "section": section,
        }))
        .expect("the start values have their form");
        assert_eq!(
            surface_start_script(
                "probe-surface",
                &start,
                &default_levels(),
                Path::new("/data"),
                Path::new("/accounts/probe")
            ),
            Err(text.to_string()),
            "the section {section} is refused"
        );
    }
}

// A view start whose dialog is an object injects it frozen into window.sokSurface, after the section (docs/spec/plugins.md#dialogs).
// contract: view.start-values.first-script
#[test]
fn the_start_values_script_injects_the_dialog() {
    let start: ViewStart = serde_json::from_value(json!({
        "origin": {"directory": null},
        "diagnostics": null,
        "section": null,
        "dialog": {"name": "edit", "opener": "tab-a"},
    }))
    .expect("the start values have their form");
    assert_eq!(
        surface_start_script("probe-surface", &start, &default_levels(), Path::new("/data"), Path::new("/accounts/probe")).expect("the start values have their form"),
        r##"window.sokSurface = Object.freeze({"surface":"probe-surface","params":null,"origin":Object.freeze({"directory":null}),"project":null,"declarations":Object.freeze({}),"diagnostics":null,"section":null,"dialog":Object.freeze({"name":"edit","opener":"tab-a"}),"icon":null,"##.to_string() + DEFAULT_LEVELS + r##","dataFolder":"/data","accountsFolder":"/accounts/probe"});"##,
        "the script sets the frozen dialog"
    );
}

// A start value script without an origin is refused; the host never builds one with a null directory in its place.
// contract: view.start-values.refuses-a-missing-origin
#[test]
fn the_start_values_script_refuses_a_missing_origin() {
    assert_eq!(
        surface_start_script(
            "probe-surface",
            &ViewStart::default(),
            &default_levels(),
            Path::new("/data"),
            Path::new("/accounts/probe")
        ),
        Err(r#"surface "probe-surface": view start origin is missing"#.to_string()),
        "the script names the missing origin"
    );
}

// The origin directory is an absolute path of a POSIX system or of Windows (docs/spec/hosts.md#absolute-paths): a relative path,
// a drive letter without a separator, a single \ at the start, the // and /<letter>: prefixes and a NUL byte are refused with the
// same text, and each absolute form is accepted.
#[test]
// contract: view.start-values.refuses-a-missing-origin
fn the_origin_directory_refuses_a_path_that_is_not_absolute() {
    let text = r#"surface "probe-surface": view start origin directory is not an absolute path"#;
    for path in [
        "relative",
        "C:x",
        r"\x",
        "/C:/x",
        "//server/share",
        "a\u{0}b",
        "C:\\a\u{0}b",
    ] {
        assert_eq!(
            view_origin_directory("probe-surface", Some(&json!({"directory": path}))),
            Err(text.to_string()),
            "the directory {path:?} is refused as not absolute"
        );
    }
    for path in ["/a", r"C:\x", "d:/x", r"\\server\share\x", r"\\?\C:\x"] {
        assert_eq!(
            view_origin_directory("probe-surface", Some(&json!({"directory": path}))),
            Ok(Some(path.to_string())),
            "the absolute directory {path:?} is accepted"
        );
    }
}

// The start value levels is the stored level of each class of the policy in force of the host writer, which the page reads only to
// skip building data that the writer would not store (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.start-values.levels
#[test]
fn the_start_values_script_carries_the_stored_level_of_each_class() {
    let start: ViewStart = serde_json::from_value(
        json!({"origin": {"directory": null}, "diagnostics": null, "section": null, "dialog": null}),
    )
    .expect("the start values have their form");
    let mut levels = default_levels();
    levels.insert("frame".to_string(), json!("debug"));
    let script = surface_start_script(
        "probe-surface",
        &start,
        &levels,
        Path::new("/data"),
        Path::new("/accounts/probe"),
    )
    .expect("the origin has its form");
    assert!(
        script.ends_with(r##","levels":Object.freeze({"call":"error","frame":"debug","input":"error","io":"error","lifecycle":"error"}),"dataFolder":"/data","accountsFolder":"/accounts/probe"});"##),
        "{script}"
    );
}

/// The start value dataFolder is the data folder of the plugin of the view, which the host creates with mode 0700 before the view
/// starts (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.start-values.data-folder
#[test]
fn the_start_values_script_carries_the_data_folder_of_the_plugin() {
    let config = tempfile::tempdir().expect("a temporary configuration directory");
    let folder = crate::documents::plugin_data_folder(config.path(), "probe")
        .expect("the data folder is created");
    assert_eq!(folder, config.path().join("plugin-data").join("probe"));
    let metadata = std::fs::metadata(&folder).expect("the data folder exists");
    assert!(metadata.is_dir());
    let mode = crate::platform::current()
        .unwrap()
        .file_mode(&folder)
        .unwrap();
    assert_eq!(mode & 0o777, 0o700);
    let start: ViewStart = serde_json::from_value(
        json!({"origin": {"directory": null}, "diagnostics": null, "section": null, "dialog": null}),
    )
    .expect("the start values have their form");
    let script = surface_start_script(
        "probe-surface",
        &start,
        &default_levels(),
        &folder,
        Path::new("/accounts/probe"),
    )
    .expect("the origin has its form");
    let want = format!(
        ",\"dataFolder\":{},\"accountsFolder\":\"/accounts/probe\"}});",
        serde_json::Value::String(folder.to_str().unwrap().to_string())
    );
    assert!(script.ends_with(&want), "{script}");
    assert!(crate::documents::plugin_data_folder(Path::new("relative"), "probe").is_err());
}

// A view start whose icon is a text injects it into window.sokSurface after the dialog; a view start without an icon carries null
// (docs/spec/native-surfaces.md#view-surfaces). The Go host runs the same case.
// contract: view.start-values.icon
#[test]
fn the_start_values_script_injects_the_icon() {
    let start: ViewStart = serde_json::from_value(json!({
        "origin": {"directory": null},
        "diagnostics": null,
        "section": null,
        "dialog": null,
        "icon": "<svg viewBox=\"0 0 24 24\"></svg>",
    }))
    .expect("the start values have their form");
    assert_eq!(
        surface_start_script("tab-b", &start, &default_levels(), Path::new("/data"), Path::new("/accounts/probe")).expect("the start values have their form"),
        r##"window.sokSurface = Object.freeze({"surface":"tab-b","params":null,"origin":Object.freeze({"directory":null}),"project":null,"declarations":Object.freeze({}),"diagnostics":null,"section":null,"dialog":null,"icon":"<svg viewBox=\"0 0 24 24\"></svg>","##.to_string() + DEFAULT_LEVELS + r##","dataFolder":"/data","accountsFolder":"/accounts/probe"});"##,
        "the script sets the icon"
    );
}

/// The start value accountsFolder is the folder of the account homes of the plugin of the view in the shared root, which the host
/// names and does not create, so a page names the home of an account as the host commands of the homes do
/// (docs/spec/plugins.md#account-homes).
// contract: view.start-values.accounts-folder
#[test]
fn the_start_values_script_carries_the_accounts_folder_of_the_plugin() {
    let root = tempfile::tempdir().expect("a temporary shared root");
    let shared =
        crate::account_run::accounts_root(Some(root.path().as_os_str().to_owned()), || {
            Err("the variable names the shared root".to_string())
        })
        .expect("the variable names the shared root");
    let folder = crate::documents::plugin_accounts_folder(&shared, "probe")
        .expect("the accounts folder is named");
    assert_eq!(folder, root.path().join("probe"));
    assert!(!folder.exists(), "the accounts folder was created");
    let config = tempfile::tempdir().expect("a temporary configuration directory");
    let homes = crate::account_run::homes(root.path(), config.path(), "probe", &[])
        .expect("accountHomes answers");
    assert_eq!(
        homes,
        serde_json::json!({"folder": folder.to_str().unwrap()}),
        "accountHomes names the start value"
    );
    let start: ViewStart = serde_json::from_value(
        json!({"origin": {"directory": null}, "diagnostics": null, "section": null, "dialog": null}),
    )
    .expect("the start values have their form");
    let script = surface_start_script(
        "probe-surface",
        &start,
        &default_levels(),
        Path::new("/data"),
        &folder,
    )
    .expect("the origin has its form");
    let want = format!(
        ",\"dataFolder\":\"/data\",\"accountsFolder\":{}}});",
        serde_json::Value::String(folder.to_str().unwrap().to_string())
    );
    assert!(script.ends_with(&want), "{script}");
    assert_eq!(
        crate::account_run::accounts_root(Some("relative".into()), || Err("unused".to_string())),
        Err("SOKSAK_ACCOUNTS_DIR relative is not an absolute path".to_string())
    );
    assert_eq!(
        crate::documents::plugin_accounts_folder(Path::new("relative"), "probe"),
        Err("SOKSAK_ACCOUNTS_DIR relative is not an absolute path".to_string())
    );
}
