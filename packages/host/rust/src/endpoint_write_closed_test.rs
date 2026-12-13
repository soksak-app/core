use super::*;

// contract: endpoint.connection.write-after-its-close-is-its-end
// The reader closes a connection when its peer ends it, and the writer can write a frame after that close: a client that closes a
// watch connection does so in ordinary use. That write is the end of the connection, a frame not sent because the peer closed, and
// no failure of the write (docs/spec/endpoint.md#closing).
#[test]
fn a_write_after_the_close_of_the_connection_is_its_end() {
    // The connection is one of the endpoint transport of the platform: a unix socket on macOS and Linux, a named pipe on Windows.
    let folder = crate::test_folder::Folder::new();
    let platform = crate::platform::current().unwrap();
    // The transport makes the folder of its sockets private to the user and refuses a folder of another mode, so the listener takes
    // a folder that does not exist yet, as the endpoint takes `sockets` of its configuration folder.
    let listener = platform
        .endpoint_listen(&folder.path().join("sockets"), "test-write-closed")
        .unwrap();
    let _peer = platform.connect_service(&listener.address()).unwrap();
    let mut local = listener.accept().unwrap();
    // The close of the reader is the close of the connection (Connection::close).
    local.close().unwrap();
    let written = write_peer_frame(&mut *local, b"\0\0\0\x02{}");
    listener.remove();
    match written {
        Err(Unsent::PeerClosed) => {}
        Err(Unsent::Failed(error)) => {
            panic!("the write after the close failed as a write: {error}")
        }
        Ok(()) => panic!("the write after the close succeeded"),
    }
}

/// A connection whose write fails as a write to a unix socket of macOS does after the socket of the peer is gone.
struct NotConnected;

impl std::io::Write for NotConnected {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::NotConnected.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// contract: endpoint.close.reply-after-peer-close
// A peer that closes its unix socket leaves the socket of the host without a connection, and a write before the reader reads that end
// fails with ENOTCONN on macOS. It is the end of the peer, as a broken pipe is (docs/spec/endpoint.md#closing).
#[test]
fn a_write_to_a_socket_that_the_peer_left_is_its_end() {
    match write_peer_frame(&mut NotConnected, b"\0\0\0\x02{}") {
        Err(Unsent::PeerClosed) => {}
        Err(Unsent::Failed(error)) => {
            panic!("the write to a socket that the peer left failed as a write: {error}")
        }
        Ok(()) => panic!("the write to a socket that the peer left succeeded"),
    }
}
