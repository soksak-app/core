use super::*;

// contract: platform.windows.login-shell.is-the-command-interpreter
#[test]
fn the_login_shell_is_the_command_interpreter_of_the_user() {
    let shell = login_shell().unwrap();
    assert_eq!(shell, std::env::var("ComSpec").unwrap());
    assert!(
        std::path::Path::new(&shell).is_file(),
        "the login shell {shell} is no file"
    );
}
