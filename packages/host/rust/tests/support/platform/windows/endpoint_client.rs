//! The endpoint client of the integration tests on Windows: a connection to the named pipe of an endpoint
//! (docs/spec/endpoint.md#transport). A read has no time limit until the test sets one: the answer of the endpoint or the end
//! of its connection ends it.

#[path = "unsupported.rs"]
mod unsupported;

pub use unsupported::*;

/// A connection to the endpoint.
pub type Connection = crate::test_system::LocalStream;

/// Connects to the endpoint pipe at address, the pipe name of `endpoint.json`.
pub fn connect(address: &str) -> Connection {
    Connection::connect(address)
        .unwrap_or_else(|error| panic!("cannot connect to {address}: {error}"))
}
