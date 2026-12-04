//! A file that the reader of a test cannot read, for the tests of a read that fails. The mode 000 stops a user that the
//! permissions of a file bind. A user that overrides them, such as uid 0 with `CAP_DAC_OVERRIDE` or `CAP_DAC_READ_SEARCH`, reads
//! any file, so for that user the reader runs through `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the
//! reader without those capabilities, and the mode stops it as the owner of the file. A user that overrides the permissions and has
//! no `setpriv` fails with that requirement.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Gives file the mode 000 and returns the command that starts program as a reader whom the mode stops: program itself when the
/// mode stops this process, which a read of the file tells, and otherwise program through `setpriv`.
pub fn lock_file(file: &Path, program: &Path) -> Command {
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o000))
        .unwrap_or_else(|error| panic!("cannot give {} the mode 000: {error}", file.display()));
    match std::fs::File::open(file) {
        // The permissions of the file bind this user, so the mode stops every reader that this process starts.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Command::new(program),
        Err(error) => panic!("cannot probe the read of {}: {error}", file.display()),
        Ok(_) => {
            let mut command = Command::new(setpriv(file));
            command
                .arg("--bounding-set")
                .arg("-dac_override,-dac_read_search")
                .arg(program);
            command
        }
    }
}

/// Gives file the mode 0600 again, so the folder of the test can be removed.
pub fn unlock_file(file: &Path) {
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))
        .unwrap_or_else(|error| panic!("cannot give {} the mode 0600: {error}", file.display()));
}

/// The `setpriv` that `PATH` of this process finds. The command of the reader clears its environment, so the search does not use
/// the `PATH` of the reader.
fn setpriv(file: &Path) -> PathBuf {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|folder| folder.join("setpriv"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!(
                "the user {} overrides the permissions of {}, and the test needs a user that the permissions bind or the command \
                 setpriv, which starts a reader without that right; PATH has no setpriv",
                // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
                unsafe { libc::geteuid() },
                file.display()
            )
        })
}
