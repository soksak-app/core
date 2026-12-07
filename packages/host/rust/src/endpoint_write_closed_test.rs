use super::*;

// contract: endpoint.connection.write-after-its-close-is-its-end
// The reader closes a connection when its peer ends it, and the writer can write a frame after that close: a client that closes a
// watch connection does so in ordinary use. That write is the end of the connection, a frame not sent because the peer closed, and
// no failure of the write (docs/spec/endpoint.md#closing).
#[test]
fn a_write_after_the_close_of_the_connection_is_its_end() {
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    let (mut local, _peer) = UnixStream::pair().unwrap();
    // The close of the reader is the shutdown of the connection (platform::darwin::endpoint).
    local.shutdown(Shutdown::Both).unwrap();
    match write_peer_frame(&mut local, b"\0\0\0\x02{}") {
        Err(Unsent::PeerClosed) => {}
        Err(Unsent::Failed(error)) => {
            panic!("the write after the close failed as a write: {error}")
        }
        Ok(()) => panic!("the write after the close succeeded"),
    }
}
