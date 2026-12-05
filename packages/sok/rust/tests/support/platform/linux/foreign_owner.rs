//! A directory of another user than the test, for the owner check of the home of the user PATH registration.

#![allow(dead_code)]

/// A directory of another user than the test, inside parent. A test that runs as root gives a new directory to the user
/// `nobody`; any other user gets `/usr`, which root owns.
pub fn foreign_owner_directory(parent: &std::path::Path) -> std::path::PathBuf {
    // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
    if unsafe { libc::geteuid() } != 0 {
        return std::path::PathBuf::from("/usr");
    }
    // SAFETY: getpwnam reads the user database for a NUL-terminated name and returns a pointer into static storage or null.
    let user = unsafe { libc::getpwnam(c"nobody".as_ptr()) };
    assert!(!user.is_null(), "the system has no user nobody");
    // SAFETY: the pointer is not null and points to the passwd record that getpwnam returned.
    let (uid, gid) = unsafe { ((*user).pw_uid, (*user).pw_gid) };
    let directory = parent.join("foreign");
    std::fs::create_dir(&directory)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", directory.display()));
    std::os::unix::fs::chown(&directory, Some(uid), Some(gid))
        .unwrap_or_else(|error| panic!("cannot give {} to nobody: {error}", directory.display()));
    directory
}
