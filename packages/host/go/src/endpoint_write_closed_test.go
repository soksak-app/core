package host

import (
	"net"
	"os"
	"strings"
	"syscall"
	"testing"
)

// closedBeforeWrite is a connection whose reader closes it, after the end of the peer, between the check of the writer for a closed
// connection and its write: the order of the race in which the write fails with net.ErrClosed.
type closedBeforeWrite struct {
	net.Conn
	closeFirst func()
}

func (c *closedBeforeWrite) Write(b []byte) (int, error) {
	c.closeFirst()
	return c.Conn.Write(b)
}

// contract: endpoint.connection.write-after-its-close-is-its-end
// A client that closes a watch connection ends it in ordinary use. When the reader closes the connection at the end of the peer while
// the writer writes a frame, the write fails with `use of closed network connection`; that failure is the end of the connection, an
// observation of the frame not sent, and no error record (docs/spec/endpoint.md#closing).
func TestAWriteThatTheCloseOfTheConnectionEndsIsNoError(t *testing.T) {
	isolateTraceRecords(t)
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	peer, err := net.Dial("tcp", listener.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	defer peer.Close()
	local, err := listener.Accept()
	if err != nil {
		t.Fatal(err)
	}
	wrapped := &closedBeforeWrite{Conn: local}
	c := &endpointConn{conn: wrapped, topics: map[topic]bool{}, out: make(chan endpointFrame, 4), done: make(chan struct{})}
	wrapped.closeFirst = func() { c.close("peer closed") }
	written := make(chan struct{})
	go func() {
		c.write()
		close(written)
	}()
	c.send([]byte(`{"jsonrpc":"2.0","method":"status.changed","params":{}}`), "status.changed")
	<-written
	if errors := bufferedTraces(t, "host.record.error"); len(errors) != 0 {
		t.Fatalf("the write after the close of the connection is an error record: %v", errors)
	}
	notSent := false
	for _, info := range bufferedTraces(t, "host.record.info") {
		if text, _ := info["text"].(string); strings.HasPrefix(text, "status.changed not sent: peer closed") {
			notSent = true
		}
	}
	if !notSent {
		t.Fatalf("no record of the frame not sent: %v", bufferedTraces(t, "host.record.info"))
	}
}

// notConnected is a connection whose write fails as a write to a unix socket of macOS does after the socket of the peer is gone.
type notConnected struct{ net.Conn }

func (c notConnected) Write([]byte) (int, error) {
	return 0, &net.OpError{Op: "write", Net: "unix", Err: os.NewSyscallError("write", syscall.ENOTCONN)}
}

// A peer that closes its unix socket leaves the socket of the host without a connection, and a write before the reader reads that end
// fails with ENOTCONN on macOS. It is the end of the peer, as a broken pipe is (docs/spec/endpoint.md#closing).
// contract: endpoint.close.reply-after-peer-close
func TestAWriteToASocketThatThePeerLeftIsNoError(t *testing.T) {
	isolateTraceRecords(t)
	local, peer := net.Pipe()
	defer peer.Close()
	c := &endpointConn{conn: notConnected{local}, topics: map[topic]bool{}, out: make(chan endpointFrame, 4), done: make(chan struct{})}
	written := make(chan struct{})
	go func() {
		c.write()
		close(written)
	}()
	c.send([]byte(`{"jsonrpc":"2.0","method":"status.changed","params":{}}`), "status.changed")
	<-written
	if errors := bufferedTraces(t, "host.record.error"); len(errors) != 0 {
		t.Fatalf("the write to a socket that the peer left is an error record: %v", errors)
	}
	if reason := c.closeReason(); reason != "peer closed" {
		t.Fatalf("the connection closed with %q, not with peer closed", reason)
	}
}
