//! A file that a process of a test cannot read and a folder in which it cannot write, for the tests of an access that fails. The
//! mode 000 of a file and the mode 0555 of a folder stop a user that the permissions bind. A user that overrides them, such as uid
//! 0 with `CAP_DAC_OVERRIDE` or `CAP_DAC_READ_SEARCH`, reads and writes any file, so for that user the process runs through
//! `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the process without those capabilities, and the mode
//! stops it as the owner of the file or the folder. A user that overrides the permissions and has no `setpriv` fails with that
//! requirement.

#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

/// Gives file the mode 000 and returns the command that starts program as a reader whom the mode stops: program itself when the
/// mode stops this process, which a read of the file tells, and otherwise program through `setpriv`.
pub fn lock_file(file: &Path, program: &Path) -> Command {
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o000))
        .unwrap_or_else(|error| panic!("cannot give {} the mode 000: {error}", file.display()));
    match std::fs::File::open(file) {
        // The permissions of the file bind this user, so the mode stops every reader that this process starts.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Command::new(program),
        Err(error) => panic!("cannot probe the read of {}: {error}", file.display()),
        Ok(_) => without_override(file, program),
    }
}

/// Gives file the mode 0600 again, so the folder of the test can be removed.
pub fn unlock_file(file: &Path) {
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))
        .unwrap_or_else(|error| panic!("cannot give {} the mode 0600: {error}", file.display()));
}

/// Gives each folder the mode 0555 and returns the command that starts program as a writer whom the mode stops: program itself
/// when the mode stops this process, which a file created in the first folder tells, and otherwise program through `setpriv`.
pub fn lock_folders(program: &Path, folders: &[&Path]) -> Command {
    let Some(first) = folders.first() else {
        panic!("lock_folders needs at least one folder");
    };
    for folder in folders {
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o555)).unwrap_or_else(
            |error| panic!("cannot give {} the mode 0555: {error}", folder.display()),
        );
    }
    let probe = first.join(".probe");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        // The permissions of the folder bind this user, so the mode stops every writer that this process starts.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Command::new(program),
        Err(error) => panic!("cannot probe the write in {}: {error}", first.display()),
        Ok(_) => {
            std::fs::remove_file(&probe)
                .unwrap_or_else(|error| panic!("cannot remove {}: {error}", probe.display()));
            without_override(first, program)
        }
    }
}

/// Gives folder the mode 0755 again, so the folder of the test can be removed.
pub fn unlock_folder(folder: &Path) {
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("cannot give {} the mode 0755: {error}", folder.display()));
}

/// The `setpriv` that `PATH` of the test process finds at the first lookup, or none. The command of a test clears its environment,
/// so the search does not use the `PATH` of that command.
static SETPRIV: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|folder| folder.join("setpriv"))
        .find(|candidate| candidate.is_file())
});

/// Returns the command that starts program through `setpriv` without `CAP_DAC_OVERRIDE` and `CAP_DAC_READ_SEARCH`, for a user
/// that overrides the permissions of path.
fn without_override(path: &Path, program: &Path) -> Command {
    let Some(setpriv) = SETPRIV.as_ref() else {
        panic!(
            "the user {} overrides the permissions of {}, and the test needs a user that the permissions bind or the command \
             setpriv, which starts a process without that right; PATH has no setpriv",
            // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
            unsafe { libc::geteuid() },
            path.display()
        );
    };
    let mut command = Command::new(setpriv);
    command
        .arg("--bounding-set")
        .arg("-dac_override,-dac_read_search")
        .arg(program);
    command
}
