//! Checks the endpoint connection, the interrupt watch and the configuration folder of the Linux module of the platform
//! interface (docs/spec/cli.md).

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixListener;

use super::Linux;
use crate::process_wait_tests::hold_the_signals;

/// The variable that makes a run of the configuration folder test the child that reads the folder.
const CONFIG_CHILD: &str = "SOKSAK_CONFIG_DIR_CHILD";

/// The text before the answer of the configuration folder that the child writes.
const CONFIG_ANSWER: &str = "configuration folder: ";

/// Runs the configuration folder test in a child process with the environment that `variables` sets or, for None, removes,
/// and returns the answer that the child wrote.
fn config_dir_with(variables: &[(&str, Option<&OsStr>)]) -> String {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "platform::linux::linux_test::the_configuration_folder_follows_xdg_config_home",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CONFIG_CHILD, "1");
    for (name, value) in variables {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "the child test gave {}: {stdout}{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
        .lines()
        // The harness writes the name of the test before the output of the test on the same line.
        .find_map(|line| line.split_once(CONFIG_ANSWER).map(|(_, answer)| answer))
        .unwrap_or_else(|| panic!("the child wrote no answer: {stdout}"))
        .to_string()
}

// The configuration folder is $XDG_CONFIG_HOME when it is absolute and ~/.config when it is missing or empty, as
// os.UserConfigDir of Go decides; a relative $XDG_CONFIG_HOME, a missing $HOME and a $HOME that is not UTF-8 are errors. The
// variables belong to the process, so each answer comes from a child process that has them.
// contract: sok.linux.config-folder-follows-xdg-config-home
#[test]
fn the_configuration_folder_follows_xdg_config_home() {
    if std::env::var_os(CONFIG_CHILD).is_some() {
        println!("{CONFIG_ANSWER}{:?}", Linux::config_dir());
        return;
    }
    let home = Some(OsStr::new("/home/user"));
    for (xdg, home, want) in [
        (
            Some(OsStr::new("/config")),
            None,
            r#"Ok("/config")"#.to_string(),
        ),
        (
            Some(OsStr::new("")),
            home,
            r#"Ok("/home/user/.config")"#.to_string(),
        ),
        (None, home, r#"Ok("/home/user/.config")"#.to_string()),
        (
            Some(OsStr::new("config")),
            home,
            r#"Err("path in $XDG_CONFIG_HOME is relative")"#.to_string(),
        ),
        (
            None,
            None,
            r#"Err("neither $XDG_CONFIG_HOME nor $HOME are defined")"#.to_string(),
        ),
        (
            None,
            Some(OsStr::from_bytes(b"/home/\xff")),
            // The child writes the answer with Debug, which writes the backslash of the escaped byte twice.
            r#"Err("HOME is not UTF-8: /home/\\xff")"#.to_string(),
        ),
    ] {
        assert_eq!(
            config_dir_with(&[("XDG_CONFIG_HOME", xdg), ("HOME", home)]),
            want,
            "XDG_CONFIG_HOME {xdg:?}, HOME {home:?}"
        );
    }
}

// A connection to the socket of an endpoint carries what it writes to the endpoint, its clone writes on the same
// connection, the closer ends it so that the endpoint reads the end, and its close succeeds; a socket path without a socket
// is an error that names it.
// contract: sok.linux.endpoint-connection-reaches-the-socket
#[test]
fn the_endpoint_connection_reaches_the_socket() {
    let folder = tempfile::tempdir().unwrap();
    let address = folder.path().join("endpoint.sock");
    let listener = UnixListener::bind(&address).unwrap();
    let mut connection = Linux::connect(address.to_str().unwrap()).unwrap();
    let (mut endpoint, _) = listener.accept().unwrap();
    connection.write_all(b"request\n").unwrap();
    let mut clone = connection.try_clone().unwrap();
    clone.write_all(b"clone\n").unwrap();
    endpoint.write_all(b"response\n").unwrap();
    let mut answer = [0; 9];
    connection.read_exact(&mut answer).unwrap();
    assert_eq!(&answer, b"response\n");
    let close = connection.closer().unwrap();
    close().unwrap();
    let mut received = Vec::new();
    endpoint.read_to_end(&mut received).unwrap();
    assert_eq!(received, b"request\nclone\n");
    clone.close().unwrap();
    connection.close().unwrap();
    let missing = folder.path().join("missing.sock");
    let error = Linux::connect(missing.to_str().unwrap())
        .err()
        .expect("a path without a socket is an error");
    assert_eq!(
        error,
        format!(
            "cannot connect to {}: No such file or directory (os error 2)",
            missing.display()
        )
    );
}

// A SIGINT or a SIGTERM that the process receives after the watch begins calls the watch with the name of the signal. The
// test raises the signal in its own process, so it holds the signal lock of the tests of the wait.
// contract: sok.linux.interrupt-names-the-signal
#[test]
fn the_interrupt_names_the_signal() {
    let _signals = hold_the_signals();
    for (name, signal) in [
        ("SIGINT", signal_hook::consts::SIGINT),
        ("SIGTERM", signal_hook::consts::SIGTERM),
    ] {
        let (sender, receiver) = std::sync::mpsc::channel();
        Linux::on_interrupt(Box::new(move |received| {
            sender.send(received).expect("send the signal name");
        }))
        .unwrap();
        signal_hook::low_level::raise(signal).expect("raise the signal");
        assert_eq!(receiver.recv(), Ok(name));
    }
}
