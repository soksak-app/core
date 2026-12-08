//! Tests of the tab files of a view surface (docs/spec/native-surfaces.md#data-files, F2043). Each test carries the contract row that it
//! checks.

use serde_json::json;

use crate::tab_file::{append, read, remove};
use crate::test_folder as folder;

fn mode(path: &std::path::Path) -> u32 {
    crate::platform::current().unwrap().file_mode(path).unwrap() & 0o777
}

// contract: data-file.tab.names-a-file-of-the-surface
#[test]
fn a_tab_file_is_a_file_of_its_surface() {
    for (surface, encoded) in [
        ("tab-a1b2c3", "tab-a1b2c3"),
        (
            "spc-abcdef/left/notes.tree",
            "spc-abcdef%2Fleft%2Fnotes.tree",
        ),
        (
            "overlay/tab-a1b2c3/guiprobe.gui",
            "overlay%2Ftab-a1b2c3%2Fguiprobe.gui",
        ),
        (
            "dialog/main/notes/@modal-1",
            "dialog%2Fmain%2Fnotes%2F%40modal-1",
        ),
    ] {
        let config = folder::Folder::new();
        let path = config.path();
        let text = "{\"text\":\"안녕\"}\n";
        assert_eq!(
            append(path, surface, "room.jsonl", text).unwrap(),
            json!({"offset": 0, "size": text.len()}),
            "{surface}"
        );
        let files = path.join("tab-files").join(encoded);
        assert_eq!(mode(&path.join("tab-files")), 0o700, "{surface}");
        assert_eq!(mode(&files), 0o700, "{surface}");
        assert_eq!(mode(&files.join("room.jsonl")), 0o600, "{surface}");
        assert_eq!(
            read(path, surface, "room.jsonl", 0, text.len() as u64).unwrap(),
            json!({"text": text, "size": text.len()}),
            "{surface}"
        );
        assert!(
            !path.join("plugin-data").exists(),
            "{surface}: a tab file wrote the data folder of a plugin"
        );
        remove(path, surface, "room.jsonl").unwrap();
        assert!(!files.join("room.jsonl").exists(), "{surface}");
        remove(path, surface, "room.jsonl").unwrap();
    }
}

// contract: data-file.tab.refuses-a-surface-without-tab-state
#[test]
fn a_tab_file_refuses_a_surface_without_tab_state() {
    let config = folder::Folder::new();
    let path = config.path();
    for surface in [
        "service/main/notes",
        "dialog/main/notes/settings",
        "dialog/main/notes/@modal-0",
        "overlay/tab-a1b2c3",
        "spc-abcdef/left",
        "Tab-A",
        "",
    ] {
        let want = format!("data file room.jsonl: surface {surface} keeps no tab state");
        assert_eq!(
            append(path, surface, "room.jsonl", "x\n").unwrap_err(),
            want
        );
        assert_eq!(read(path, surface, "room.jsonl", 0, 0).unwrap_err(), want);
        assert_eq!(remove(path, surface, "room.jsonl").unwrap_err(), want);
    }
    for name in ["../x", "a/b", ""] {
        assert_eq!(
            append(path, "tab-a1b2c3", name, "x\n").unwrap_err(),
            format!("data file {name} is not a file name")
        );
    }
    assert!(!path.join("tab-files").exists());
}
