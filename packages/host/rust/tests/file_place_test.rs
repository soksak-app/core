//! The save place of a new document (docs/spec/plugins.md#pluginjson): the chosen file is answered relative to the project
//! root, and a place outside the root or a name that is not a file name is refused. The same cases run in the Go host.

use soksak_host_test_support::folder;

// The test framework of the library names the framework and the menu of the host through these paths.
mod framework {}
mod menu {}
use soksak_host_test_support::test_framework;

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
    soksak_host_test_support::test_system::link(&root, &link).unwrap();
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
    soksak_host_test_support::test_system::link(&other, &escape).unwrap();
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

/// Writes the common setting projectsFolder of the configuration directory config and returns its value, a folder that does not
/// exist yet.
fn projects_folder_setting(config: &Path) -> PathBuf {
    let projects = config.join("projects");
    let settings =
        serde_json::json!({"format": 1, "projectsFolder": projects.display().to_string()});
    std::fs::write(config.join("settings.json"), settings.to_string()).unwrap();
    projects
}

// contract: native-host.folder-save.answers-the-chosen-absolute-path
#[test]
fn a_folder_save_answers_the_path_the_panel_chose_or_none() {
    let (app, framework) = test_framework::application_with_queue();
    // The application adds the dialog state and the workspace at its start, and the save panel reads them.
    app.manage(soksak_host::dialog::Dialogs::new(|_, _| {}));
    let config = folder::Folder::new();
    let projects = projects_folder_setting(config.path());
    app.manage(soksak_host::workspace::Workspace::new(config.path().into()));
    let window = app.window_of(Arc::new(test_framework::FixtureFrontend::named("main")));
    let request = || FolderSaveRequest {
        suggested_name: "new-project".to_string(),
    };
    // The panel answers an absolute path of the system, as a person chooses one.
    let chosen = std::env::temp_dir().join("person").join("new-project");
    framework.answer_save(Some(chosen.clone()));
    assert_eq!(
        folder_save(&window, request()),
        Ok(Some(chosen.display().to_string())),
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
        vec![format!("new-project in {}", projects.display()); 2],
        "one save panel named new-project for each call"
    );
}

// The save panel of a folder save opens in the projects folder of the common settings, which the host creates when it does not
// exist.
// contract: native-host.folder-save.opens-in-the-projects-folder
#[test]
fn a_folder_save_opens_the_save_panel_in_the_projects_folder() {
    let (app, framework) = test_framework::application_with_queue();
    app.manage(soksak_host::dialog::Dialogs::new(|_, _| {}));
    let config = folder::Folder::new();
    let projects = projects_folder_setting(config.path());
    app.manage(soksak_host::workspace::Workspace::new(config.path().into()));
    let window = app.window_of(Arc::new(test_framework::FixtureFrontend::named("main")));
    framework.answer_save(None);
    let request = FolderSaveRequest {
        suggested_name: "new-project".to_string(),
    };
    assert_eq!(folder_save(&window, request), Ok(None), "a cancelled panel");
    assert_eq!(
        framework.saves(),
        [format!("new-project in {}", projects.display())],
        "one save panel in the projects folder"
    );
    assert!(
        projects.is_dir(),
        "the projects folder {projects:?} is created"
    );
}
