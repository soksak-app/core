//! Checks that the environment of a sidecar process puts the folder of the host executable, where the application bundle holds
//! sok, first on PATH (docs/spec/sidecars.md#processes-of-a-surface).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use super::{sidecar_environment, sidecar_path};

/// The PATH value that lists the folders in their order, joined by the list separator of the system.
fn list(folders: &[&str]) -> String {
    std::env::join_paths(folders)
        .unwrap()
        .into_string()
        .unwrap()
}

// contract: sidecars.environment.sok-folder-first-on-path
#[test]
fn a_sidecar_environment_puts_the_sok_folder_first_on_path() {
    let executable = std::env::current_exe().expect("test executable");
    let folder = executable.parent().expect("test executable folder");
    let folder_text = folder.to_str().expect("a UTF-8 folder");
    let base = BTreeMap::from([(
        "PATH".to_string(),
        list(&["/usr/bin", folder_text, "/opt/bin"]),
    )]);
    let mut command = Command::new("sidecar");
    sidecar_environment(&mut command, Path::new("/fixture/config"), Some(base))
        .expect("sidecar environment");
    let paths: Vec<String> = command
        .get_envs()
        .filter(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, value)| {
            value
                .expect("PATH of the sidecar")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        paths,
        vec![list(&[folder_text, "/usr/bin", "/opt/bin"])],
        "sidecar PATH"
    );
}

/// The environment of a sidecar holds one PATH entry: the first entry that the name rule of the platform names PATH takes the new
/// list under its own name, and every other such entry is dropped. The rule of macOS and Linux is the exact name, and the rule of
/// Windows ignores the letter case, where the logon environment names the entry Path
/// (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
#[test]
fn the_sidecar_path_takes_the_one_path_entry_of_the_name_rule() {
    let sok_folder = Path::new("/fixture/sok");
    let entry = |name: &str, value: &str| (OsString::from(name), OsString::from(value));
    let base = vec![
        entry("HOME", "/home/person"),
        entry("Path", &list(&["/usr/bin", "/fixture/sok"])),
        entry("path", "/other"),
        entry("TERM", "xterm"),
    ];
    let exact = |name: &str| name == "PATH";
    let any_case = |name: &str| name.eq_ignore_ascii_case("PATH");
    let mut with_path = base.clone();
    with_path.push(entry("PATH", "/fixture/sok"));
    assert_eq!(
        sidecar_path(base.clone(), sok_folder, &exact),
        Ok(with_path)
    );
    assert_eq!(
        sidecar_path(base, sok_folder, &any_case),
        Ok(vec![
            entry("HOME", "/home/person"),
            entry("Path", &list(&["/fixture/sok", "/usr/bin"])),
            entry("TERM", "xterm"),
        ])
    );
}
