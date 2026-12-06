//! Checks the start of the gpuikit application (main.rs): the application reads its environment declaration from the staged
//! frontend folder next to its executable, and a folder without a valid declaration ends it with status 1 and the error of the
//! start before a window opens.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A new empty folder of the case in the temporary folder of the system, which the test removes.
fn case_folder(case: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("sok-gpuikit-main-{}-{case}", std::process::id()));
    std::fs::create_dir(&folder).expect("the folder of the case is created");
    folder
}

/// Runs a copy of the application in folder, whose frontend folder is the one next to the copy, and returns its status and its
/// standard error.
fn run_in(folder: &Path) -> (Option<i32>, String) {
    let program = folder.join("sok-gpuikit");
    std::fs::copy(env!("CARGO_BIN_EXE_sok-gpuikit"), &program).expect("the application is copied");
    let output = Command::new(&program)
        .output()
        .expect("the application starts");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

// Without the environment declaration in the frontend folder the application ends with status 1 and names the missing file.
#[test]
fn a_frontend_folder_without_the_environment_declaration_ends_the_start() {
    let folder = case_folder("missing");
    let (status, text) = run_in(&folder);
    std::fs::remove_dir_all(&folder).expect("the folder of the case is removed");
    assert_eq!(status, Some(1), "the application wrote {text:?}");
    assert!(
        text.contains("the frontend folder holds no environment.json"),
        "the application wrote {text:?}"
    );
}

// An environment declaration that is no JSON ends the start with status 1 and the error of the declaration.
#[test]
fn an_environment_declaration_that_is_no_json_ends_the_start() {
    let folder = case_folder("invalid");
    std::fs::create_dir(folder.join("frontend")).expect("the frontend folder is created");
    std::fs::write(folder.join("frontend/environment.json"), "{")
        .expect("the declaration is written");
    let (status, text) = run_in(&folder);
    std::fs::remove_dir_all(&folder).expect("the folder of the case is removed");
    assert_eq!(status, Some(1), "the application wrote {text:?}");
    assert!(
        text.contains("environment.json: EOF while parsing"),
        "the application wrote {text:?}"
    );
}
