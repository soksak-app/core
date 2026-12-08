//! The user variables and the unwritable folder of the setup tests on macOS, which keeps the PATH of the user in the start files of
//! the login shell, which a test writes in a home of its own.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The user variables of a test: macOS holds no user variables apart from the login shell, so nothing is kept.
pub struct UserEnvironment;

/// Does nothing: the start files of the login shell of a test lie in the home of the test.
pub fn isolate_user_environment() -> UserEnvironment {
    UserEnvironment
}

/// "": macOS holds no user variable Path apart from the login shell.
pub fn user_path() -> String {
    String::new()
}

/// A folder of the mode 0555 until the value ends, when it takes the mode 0755 again so the test can remove it.
pub struct UnwritableFolder(std::path::PathBuf);

/// Gives the folder at path the mode 0555. It panics on any error.
pub fn unwritable_folder(path: &Path) -> UnwritableFolder {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o555))
        .unwrap_or_else(|error| panic!("the mode 0555 of {}: {error}", path.display()));
    UnwritableFolder(path.to_path_buf())
}

impl Drop for UnwritableFolder {
    fn drop(&mut self) {
        if let Err(error) =
            std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755))
        {
            let message = format!("the mode 0755 of {}: {error}", self.0.display());
            // A panic during the unwinding of a failed assertion aborts the process, so that case reports on stderr.
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

/// The reason that the setup operations record for an access that the mode of a file refuses: the text of EACCES.
pub fn denied_reason() -> String {
    "permission denied".to_string()
}
