//! The endpoint client of the integration tests on Linux, where the host has no endpoint: a connection fails its test. A
//! connection has the type of the Unix socket API that the tests call, so the tests compile on Linux.

use std::os::unix::net::UnixStream;

/// The type of a connection, which no call produces on Linux.
pub type Connection = UnixStream;

/// Fails the test: the endpoint is not implemented on Linux.
pub fn connect(_address: &str) -> Connection {
    panic!("connect is not implemented on linux")
}
