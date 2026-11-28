//! The save place of a new document (docs/spec/plugins.md#pluginjson): the chosen file is answered relative to the project
//! root, and a place outside the root or a name that is not a file name is refused. The same cases run in the Go host.

#[path = "support/folder.rs"]
mod folder;

// The test framework of the library names the framework and the menu of the host through these paths.
mod framework {
    pub use soksak_host::framework::*;
}
mod menu {
    pub use soksak_host::menu::*;
}
#[path = "support/framework.rs"]
#[allow(dead_code)]
mod test_framework;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use soksak_host::file_place::{
    FolderSaveRequest, check_folder_save_name, check_name, folder_save, relative,
};
use soksak_host::framework::Manager;

// contract: files.place.answers-the-path-inside-the-project
#[test]
fn a_place_inside_the_project_is_answered_relative_to_the_root() {
    let base = folder::Folder::new();
    let root = base.path().join("project");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let link = base.path().join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    let cases: [(&Path, std::path::PathBuf, &str); 4] = [
        (&root, root.join("plan.hwp"), "plan.hwp"),
        (&root, root.join("docs").join("plan.hwp"), "docs/plan.hwp"),
        (&link, root.join("docs").join("plan.hwp"), "docs/plan.hwp"),
        (&root, link.join("docs").join("plan.hwp"), "docs/plan.hwp"),
    ];
    for (root, chosen, want) in cases {
        assert_eq!(
            relative(root, &chosen).as_deref(),
            Ok(want),
            "relative({root:?}, {chosen:?})"
        );
    }
}

// contract: files.place.refuses-a-place-outside-the-project
#[test]
fn a_place_outside_the_project_is_refused() {
    let base = folder::Folder::new();
    let root = base.path().join("project");
    let other = base.path().join("other");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let escape = root.join("escape");
    std::os::unix::fs::symlink(&other, &escape).unwrap();
    for chosen in [
        other.join("plan.hwp"),
        root.clone(),
        root.join("..").join("other").join("plan.hwp"),
        escape.join("plan.hwp"),
    ] {
        let want = format!(
            "file place: {} is outside the project {}",
            chosen.display(),
            root.display()
        );
        assert_eq!(
            relative(&root, &chosen),
            Err(want),
            "relative({root:?}, {chosen:?})"
        );
    }
}

// contract: files.place.refuses-a-name-that-is-not-a-file-name
#[test]
fn a_place_name_that_is_not_a_file_name_is_refused() {
    for name in ["", ".", "..", "a/b", "a\\b"] {
        assert_eq!(
            check_name(name),
            Err(format!("file place: name {name} is not a file name"))
        );
    }
    assert_eq!(check_name("plan.hwp"), Ok(()));
}

// contract: native-host.folder-save.refuses-a-name-that-is-not-a-path-element
#[test]
fn a_folder_save_name_that_is_not_a_path_element_is_refused() {
    for name in ["", ".", "..", "a/b", "a\\b", "a\0b"] {
        assert_eq!(
            check_folder_save_name(name),
            Err(format!("folder save: name {name} is not a file name")),
            "check_folder_save_name({name:?})"
        );
    }
    assert_eq!(check_folder_save_name("new-project"), Ok(()));
}

// contract: native-host.folder-save.answers-the-chosen-absolute-path
#[test]
fn a_folder_save_answers_the_path_the_panel_chose_or_none() {
    let (app, framework) = test_framework::application_with_queue();
    // The application adds the dialog state at its start, and the save panel reads it.
    app.manage(soksak_host::dialog::Dialogs::new(|_, _| {}));
    let window = app.window_of(Arc::new(test_framework::FixtureFrontend::named("main")));
    let request = || FolderSaveRequest {
        suggested_name: "new-project".to_string(),
    };
    framework.answer_save(Some(PathBuf::from("/person/new-project")));
    assert_eq!(
        folder_save(&window, request()),
        Ok(Some("/person/new-project".to_string())),
        "the chosen path"
    );
    framework.answer_save(None);
    assert_eq!(
        folder_save(&window, request()),
        Ok(None),
        "a cancelled panel"
    );
    assert_eq!(
        framework.saves(),
        ["new-project", "new-project"],
        "one save panel named new-project for each call"
    );
}
