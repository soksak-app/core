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
