//! A file that the reader of a test cannot read, for the tests of a read that fails. The operating system of the tests
//! (`support/platform/system.rs`) makes the file unreadable: the mode 000 on macOS and Linux, and on Windows an access list that
//! denies the user of the process the read of the data and gives no other user any access. The mode 000 stops a user that the
//! permissions of a file bind. A user that overrides them, such as uid 0 with `CAP_DAC_OVERRIDE` or `CAP_DAC_READ_SEARCH`, reads
//! any file, so for that user the reader runs through `setpriv --bounding-set -dac_override,-dac_read_search`, which starts the
//! reader without those capabilities, and the mode stops it as the owner of the file. A user that overrides the permissions and has
//! no `setpriv` fails with that requirement. The entry that denies the read on Windows binds the user of the process, so a reader
//! there is always the program itself.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Makes file unreadable and returns the command that starts program as a reader whom the file refuses: program itself when the
/// file refuses this process, which a read of the file tells, and otherwise program through `setpriv`.
pub fn lock_file(file: &Path, program: &Path) -> Command {
    crate::system::make_unreadable(file)
        .unwrap_or_else(|error| panic!("cannot make {} unreadable: {error}", file.display()));
    match std::fs::File::open(file) {
        // The permissions of the file bind this user, so they stop every reader that this process starts.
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

/// Gives file the private access of its user again, so the folder of the test can be removed.
pub fn unlock_file(file: &Path) {
    crate::system::make_readable(file)
        .unwrap_or_else(|error| panic!("cannot make {} readable: {error}", file.display()));
}

/// The reason that the sok gives for a read that the file refuses: the text of the error of the system, without the code that the
/// standard library appends and with a lowercase first letter, as a file error of the sok writes its reason (contract
/// cli.file.errors-name-the-path-and-the-reason).
pub fn denied_read_reason() -> String {
    let error = crate::system::denied_read();
    let text = error.to_string();
    let code = format!(
        " (os error {})",
        error
            .raw_os_error()
            .expect("the error of the system has a code")
    );
    let mut letters = text.trim_end_matches(code.as_str()).chars();
    let first = letters.next().expect("the reason has a first letter");
    first.to_lowercase().chain(letters).collect()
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
                crate::system::effective_user(),
                file.display()
            )
        })
}
