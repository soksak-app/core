//! The login shell of the user on Windows is the command interpreter that the variable ComSpec of the environment of the user
//! names (docs/spec/cli.md#agents-in-the-application). Windows keeps no shell in the account of a user, as the user database of
//! Unix does; the system sets ComSpec in the environment of every logon, and programs start the command interpreter through it.

/// The value of ComSpec, which must be an absolute path.
pub fn login_shell() -> Result<String, String> {
    let shell = std::env::var("ComSpec")
        .map_err(|error| format!("login shell: the environment names no ComSpec: {error}"))?;
    if shell.is_empty() {
        return Err("login shell: the environment names no ComSpec".to_string());
    }
    if !std::path::Path::new(&shell).is_absolute() {
        return Err(format!(
            "login shell: ComSpec {shell} is not an absolute path"
        ));
    }
    Ok(shell)
}

#[cfg(test)]
#[path = "login_shell_test.rs"]
mod tests;
