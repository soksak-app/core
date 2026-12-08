//! A file that a process of a test cannot read and a folder in which it cannot write, for the tests of an access that fails. The
//! operating system of the tests (`support/platform/system.rs`) makes the file unreadable: the mode 000 on macOS and Linux, and on
//! Windows an access list that denies the user of the process the read of the data and gives no other user any access. The mode 000
//! of a file and the mode 0555 of a folder stop a user that the permissions bind. A user that overrides them, such as uid 0 with
//! `CAP_DAC_OVERRIDE` or `CAP_DAC_READ_SEARCH`, reads and writes any file, so for that user the process runs through
//! `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the process without those capabilities, and the mode
//! stops it as the owner of the file or the folder. A user that overrides the permissions and has no `setpriv` fails with that
//! requirement. The entry that denies the read on Windows binds the user of the process, so a reader there is always the program
//! itself.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

/// Makes file unreadable and returns the command that starts program as a reader whom the file refuses: program itself when the
/// file refuses this process, which a read of the file tells, and otherwise program through `setpriv`.
pub fn lock_file(file: &Path, program: &Path) -> Command {
    crate::system::make_unreadable(file)
        .unwrap_or_else(|error| panic!("cannot make {} unreadable: {error}", file.display()));
    match std::fs::File::open(file) {
        // The permissions of the file bind this user, so they stop every reader that this process starts.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Command::new(program),
        Err(error) => panic!("cannot probe the read of {}: {error}", file.display()),
        Ok(_) => without_override(file, program),
    }
}

/// Gives file the private access of its user again, so the folder of the test can be removed.
pub fn unlock_file(file: &Path) {
    crate::system::make_readable(file)
        .unwrap_or_else(|error| panic!("cannot make {} readable: {error}", file.display()));
}

/// Makes each folder unwritable, the mode 0555 on Unix, and returns the command that starts program as a writer whom it stops:
/// program itself when it stops this process, which a file created in the first folder tells, and otherwise program through
/// `setpriv`.
pub fn lock_folders(program: &Path, folders: &[&Path]) -> Command {
    let Some(first) = folders.first() else {
        panic!("lock_folders needs at least one folder");
    };
    for folder in folders {
        crate::system::make_unwritable(folder)
            .unwrap_or_else(|error| panic!("cannot make {} unwritable: {error}", folder.display()));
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

/// Makes folder writable again (the mode 0755 on Unix), so the folder of the test can be removed.
pub fn unlock_folder(folder: &Path) {
    crate::system::make_writable(folder)
        .unwrap_or_else(|error| panic!("cannot make {} writable: {error}", folder.display()));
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
            crate::system::effective_user(),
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

/// The reason that the sok gives for a read that the file refuses: the text that the contract states for the error code of the
/// system, with a lowercase first letter, as a file error of the sok writes its reason (contract
/// cli.file.errors-name-the-path-and-the-reason).
pub fn denied_read_reason() -> String {
    error_reason(&crate::system::denied_read())
}

/// The reason that the sok gives for an error of the system: the text that the contract states for its code, with a lowercase
/// first letter (contract cli.file.errors-name-the-path-and-the-reason).
pub fn error_reason(error: &std::io::Error) -> String {
    let code = error
        .raw_os_error()
        .expect("the error of the system has a code");
    let text = crate::system::system_text(code);
    let mut letters = text.chars();
    let first = letters.next().expect("the reason has a first letter");
    first.to_lowercase().chain(letters).collect()
}
