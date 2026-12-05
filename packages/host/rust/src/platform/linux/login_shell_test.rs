use super::login_shell::login_shell;

// The login shell is the one that the user database names for the user of the process
// (docs/spec/cli.md#agents-in-the-application).
// contract: setup.host.reads-the-login-shell-environment
#[test]
fn the_login_shell_is_the_shell_of_the_user_database() {
    let uid = unsafe { libc::getuid() };
    let output = std::process::Command::new("getent")
        .args(["passwd", &uid.to_string()])
        .output()
        .unwrap();
    assert!(output.status.success(), "getent: {output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    let fields: Vec<&str> = text.trim().split(':').collect();
    assert_eq!(fields.len(), 7, "getent printed {text:?}");
    assert_eq!(login_shell(), Ok(fields[6].to_string()));
}
