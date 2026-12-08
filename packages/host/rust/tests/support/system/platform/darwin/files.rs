//! The file facilities of the integration tests on macOS: directories with a Unix mode, symbolic links, the inode of a file, and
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

/// Runs `action` and returns its result. The file permission bits bind each process of Darwin except one of uid 0, which
/// passes them, and Darwin has no capability that a process of uid 0 can remove for an action; so a test that runs as uid 0
/// fails here.
pub fn with_file_permissions<T>(action: impl FnOnce() -> T) -> T {
    assert!(
        unsafe { libc::geteuid() } != 0,
        "a process of uid 0 passes the file permission bits on darwin"
    );
    action()
}
