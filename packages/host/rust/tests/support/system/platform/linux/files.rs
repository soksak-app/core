//! The file facilities of the integration tests on Linux: directories with a Unix mode, symbolic links, the inode of a file, and
//! the actions that the file permission bits bind.

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

/// Creates the directory path with the Unix mode mode.
pub fn create_dir_with_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(mode).create(path)
}

/// Creates at link a symbolic link that points to target.
pub fn link(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// The inode of the file at path, which changes when a write replaces the file.
pub fn file_inode(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .ino()
}

/// Runs `action` on the calling thread while the file permission bits bind the thread as they bind a process of an ordinary
/// user, and returns its result. A process of uid 0 passes the permission bits by the capabilities CAP_DAC_OVERRIDE and
/// CAP_DAC_READ_SEARCH, so a mode that refuses a read, a write or a removal refuses nothing to it. Linux keeps the capability
/// sets for each thread, and a thread that the calling thread starts takes its sets: the function removes both capabilities
/// from the effective set of the calling thread for the action and gives the earlier set back after it, also when the action
/// panics. A thread without them keeps its set.
pub fn with_file_permissions<T>(action: impl FnOnce() -> T) -> T {
    use caps::{CapSet, Capability};
    /// Gives the effective set back when the action returns or unwinds.
    struct Restore(caps::CapsHashSet);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Err(error) = caps::set(None, CapSet::Effective, &self.0) {
                let message = format!("give the file capabilities back: {error}");
                // A panic during the unwinding of a failed assertion aborts the process, so that case reports on stderr.
                if std::thread::panicking() {
                    eprintln!("{message}");
                } else {
                    panic!("{message}");
                }
            }
        }
    }
    let held = caps::read(None, CapSet::Effective)
        .unwrap_or_else(|error| panic!("read the effective capabilities: {error}"));
    let mut bound = held.clone();
    bound.remove(&Capability::CAP_DAC_OVERRIDE);
    bound.remove(&Capability::CAP_DAC_READ_SEARCH);
    caps::set(None, CapSet::Effective, &bound)
        .unwrap_or_else(|error| panic!("remove the file capabilities: {error}"));
    let _restore = Restore(held);
    action()
}
