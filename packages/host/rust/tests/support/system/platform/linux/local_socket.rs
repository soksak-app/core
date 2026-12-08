//! The local socket of the integration tests on Linux: a Unix socket at a path of the file system, which is its address.

use std::path::Path;

/// The local socket listener of the tests: a Unix socket.
pub type Listener = std::os::unix::net::UnixListener;

/// The address that a test listens on at path and writes in `endpoint.json`: the path of its socket.
pub fn endpoint_address(path: &Path) -> String {
    path.display().to_string()
}

/// The transport of the endpoint in `endpoint.json` (docs/spec/endpoint.md#transport).
pub const ENDPOINT_TRANSPORT: &str = "unix";

/// Whether the socket of an endpoint exists at address.
pub fn endpoint_address_exists(address: &str) -> bool {
    Path::new(address).exists()
}

/// Connects to the local socket at address, the path of its socket.
pub fn connect_local(address: &str) -> std::io::Result<std::os::unix::net::UnixStream> {
    std::os::unix::net::UnixStream::connect(address)
}

/// Binds a listener at path.
pub fn bind_listener(path: &Path) -> std::io::Result<Listener> {
    Listener::bind(path)
}
