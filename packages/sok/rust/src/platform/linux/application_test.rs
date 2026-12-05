//! Checks the start of an application folder on Linux (docs/spec/installation.md#application-forms).

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::application;

/// Writes an application folder under `parent` whose executable writes its arguments, whether it leads its session and the
/// activation variables of its environment to a named pipe, and returns the folder and the pipe. A read of the pipe blocks
/// until the started executable opens it, so the test waits for the start without a timer.
fn started_application(parent: &Path) -> (PathBuf, PathBuf) {
    let folder = parent.join("soksak");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("version"), "0.0.9\n").unwrap();
    let pipe = parent.join("started");
    let name = CString::new(pipe.as_os_str().as_bytes()).unwrap();
    // SAFETY: the name is a valid C string that lives for the call.
    assert_eq!(
        unsafe { libc::mkfifo(name.as_ptr(), 0o600) },
        0,
        "mkfifo {}: {}",
        pipe.display(),
        std::io::Error::last_os_error()
    );
    let script = format!(
        "#!/bin/sh\nset -- \"$@\" \"$(cut -d ' ' -f 6 /proc/$$/stat)\"\n{{\n  for argument in \"$@\"; do printf 'argument %s\\n' \"$argument\"; done\n  printf 'pid %s\\n' \"$$\"\n  printf 'DESKTOP_STARTUP_ID %s\\n' \"${{DESKTOP_STARTUP_ID-unset}}\"\n  printf 'XDG_ACTIVATION_TOKEN %s\\n' \"${{XDG_ACTIVATION_TOKEN-unset}}\"\n}} > {}\n",
        pipe.display()
    );
    let executable = folder.join("sok-fixture");
    std::fs::write(&executable, script).unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    (folder, pipe)
}

/// Checks the lines of a started fixture: the arguments, then the session as the last argument, which must be the pid of the
/// fixture because the start makes it the leader of a new session, and then the activation variables.
fn started(pipe: &Path, arguments: &[String], startup: &str, token: &str) {
    let text = std::fs::read_to_string(pipe).unwrap();
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    assert_eq!(
        lines.len(),
        arguments.len() + 4,
        "the application wrote {lines:?}"
    );
    for (line, argument) in lines.iter().zip(arguments) {
        assert_eq!(
            *line,
            format!("argument {argument}"),
            "the application wrote {lines:?}"
        );
    }
    let session = lines[arguments.len()].trim_start_matches("argument ");
    let pid = lines[arguments.len() + 1].trim_start_matches("pid ");
    assert_eq!(
        session, pid,
        "the application runs in another session than its own"
    );
    assert_eq!(
        lines[arguments.len() + 2..],
        [
            format!("DESKTOP_STARTUP_ID {startup}"),
            format!("XDG_ACTIVATION_TOKEN {token}")
        ],
        "the activation variables of the application"
    );
}

// A start without activation gives the application the arguments in a new session and no activation variable, so the
// window manager or the compositor keeps the active window; a start with activation passes the variables of sok. The
// variables belong to the process, so the scenario runs in a child process that has them.
// contract: sok.linux.start-without-activation-passes-no-activation-variable
#[test]
fn the_start_without_activation_passes_no_activation_variable() {
    let arguments = ["--config-dir".to_string(), "/config with space".to_string()];
    if std::env::var_os("SOKSAK_ACTIVATION_CHILD").is_some() {
        let parent = tempfile::tempdir().unwrap();
        let (folder, pipe) = started_application(parent.path());
        application::open(&folder, &arguments, false).unwrap();
        started(&pipe, &arguments, "unset", "unset");
        let parent = tempfile::tempdir().unwrap();
        let (folder, pipe) = started_application(parent.path());
        application::open(&folder, &arguments, true).unwrap();
        started(&pipe, &arguments, "launcher_TIME42", "token");
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "platform::linux::application_test::the_start_without_activation_passes_no_activation_variable",
            "--nocapture",
        ])
        .env("SOKSAK_ACTIVATION_CHILD", "1")
        .env("DESKTOP_STARTUP_ID", "launcher_TIME42")
        .env("XDG_ACTIVATION_TOKEN", "token")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "the child test gave {}: {stdout}{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
