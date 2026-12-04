//! The endpoint client of the integration tests on Linux: a connection to the unix socket of an endpoint. A read has no time
//! limit: the answer of the endpoint or the end of its connection ends it.

use std::os::unix::net::UnixStream;

/// A connection to the endpoint.
pub type Connection = UnixStream;

/// Connects to the endpoint socket at address.
pub fn connect(address: &str) -> Connection {
    UnixStream::connect(address)
        .unwrap_or_else(|error| panic!("cannot connect to {address}: {error}"))
}

/// The length limit in bytes of a unix socket path: `sockaddr_un.sun_path` has 108 bytes, and the last of them is the terminating
/// NUL.
pub fn socket_path_limit() -> usize {
    107
}

/// A directory of another user than the test, inside parent. A test that runs as root gives a new directory to the user
/// `nobody`; any other user gets `/usr`, which root owns.
pub fn foreign_owner_directory(parent: &std::path::Path) -> std::path::PathBuf {
    if unsafe { libc::geteuid() } != 0 {
        return std::path::PathBuf::from("/usr");
    }
    let user = unsafe { libc::getpwnam(c"nobody".as_ptr()) };
    assert!(!user.is_null(), "the system has no user nobody");
    let (uid, gid) = unsafe { ((*user).pw_uid, (*user).pw_gid) };
    let directory = parent.join("foreign");
    std::fs::create_dir(&directory)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", directory.display()));
    std::os::unix::fs::chown(&directory, Some(uid), Some(gid))
        .unwrap_or_else(|error| panic!("cannot give {} to nobody: {error}", directory.display()));
    directory
}
