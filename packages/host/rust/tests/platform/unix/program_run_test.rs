//! The lookup of a bare name over a regular file without an execute bit on macOS and Linux: Windows keeps no execute bit, and a
//! file under a program file name of Windows is a program by its extension (docs/spec/native-surfaces.md#program-runs).
#![cfg(unix)]

use std::ffi::OsString;
use std::path::Path;

use soksak_host::program_run::{Declaration, Declarations, ProgramRuns, Request};
use soksak_host_test_support::folder;

/// Writes the script with the body at path with the Unix mode.
fn script(path: &Path, body: &str, mode: u32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    soksak_host::platform::current()
        .unwrap()
        .set_file_mode(path, mode)
        .unwrap();
}

/// The request of a run of the declared bare name soksak-run-tool in the project with the PATH of the folders.
fn request(id: u64, project: &Path, folders: &[&Path]) -> Request {
    Request {
        surface: "surface-a".to_string(),
        plugin: "plugin-a".to_string(),
        id,
        name: "run".to_string(),
        args: Vec::new(),
        project: Some(project.to_path_buf()),
        plugin_folder: Ok(project.join("plugin")),
        environment: vec![(
            OsString::from("PATH"),
            std::env::join_paths(folders).unwrap(),
        )],
        account: None,
    }
}

// A regular file without an execute bit is a candidate of the PATH that execve refuses with EACCES: the lookup passes it to the
// next folder, and the run fails with the denial of that candidate when no later folder holds the program.
// contract: program.run.path-lookup-passes-as-exec
#[test]
fn a_file_without_an_execute_bit_passes_to_the_next_folder_of_the_path() {
    let project = folder::Folder::new();
    let plain = project.path().join("plain");
    let candidate = plain.join("soksak-run-tool");
    script(&candidate, "echo plain", 0o644);
    let tools = project.path().join("tools");
    script(&tools.join("soksak-run-tool"), "echo found", 0o755);
    let runs = ProgramRuns::new();
    runs.declare(
        "surface-a",
        "plugin-a",
        Declarations::from([(
            "run".to_string(),
            Declaration {
                program: "soksak-run-tool".to_string(),
                slots: Vec::new(),
            },
        )]),
    );
    let finished = runs
        .run(request(1, project.path(), &[&plain, &tools]))
        .expect("the run of the program of the later folder");
    assert_eq!(finished.stdout.text, "found\n");
    assert_eq!(
        runs.run(request(2, project.path(), &[&plain])),
        Err(format!(
            "program soksak-run-tool: permission denied: {}",
            candidate.display()
        ))
    );
}
