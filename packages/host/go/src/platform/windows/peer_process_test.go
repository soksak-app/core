//go:build windows

package windows

// The named pipe of the endpoint, the process of a connection and the entry of a process in the process table
// (docs/spec/endpoint.md#transport, docs/spec/sidecars.md#process-identity), read from a real pipe and a real child process.

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"io"
	"net"
	"os"
	"os/exec"
	"testing"
	"time"
	"unsafe"

	"github.com/Microsoft/go-winio"
	"golang.org/x/sys/windows"
)

// listenForTest opens the endpoint pipe of an application name of this test and its connection from a client of this process.
func listenForTest(t *testing.T, application string) (net.Listener, string, net.Conn, net.Conn) {
	t.Helper()
	listener, endpoint, err := implementation{}.Listen(t.TempDir(), application)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	if want := fmt.Sprintf(`\\.\pipe\soksak-%s-%d`, application, os.Getpid()); endpoint.Transport != "pipe" || endpoint.Address != want {
		t.Fatalf("endpoint = %+v; want the pipe %s", endpoint, want)
	}
	// The listener of go-winio makes an instance that a client can open only while an Accept waits, so the client connects
	// during the Accept.
	type dialed struct {
		conn net.Conn
		err  error
	}
	dial := make(chan dialed, 1)
	go func() {
		timeout := 5 * time.Second
		client, err := winio.DialPipe(endpoint.Address, &timeout)
		dial <- dialed{client, err}
	}()
	conn, err := listener.Accept()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { conn.Close() })
	client := <-dial
	if client.err != nil {
		t.Fatal(client.err)
	}
	t.Cleanup(func() { client.conn.Close() })
	return listener, endpoint.Address, client.conn, conn
}

// frameCount and frameSize make each direction carry 4 MiB, far over the buffer of the pipe, so a write that waits for a read
// of the other direction never ends.
const (
	frameCount = 64
	frameSize  = 64 << 10
)

// sendFrames writes frameCount frames of the endpoint framing whose bytes are mark.
func sendFrames(conn net.Conn, mark byte) error {
	body := bytes.Repeat([]byte{mark}, frameSize)
	for range frameCount {
		var length [4]byte
		binary.BigEndian.PutUint32(length[:], frameSize)
		if _, err := conn.Write(append(length[:], body...)); err != nil {
			return err
		}
	}
	return nil
}

// receiveFrames reads frameCount frames and checks that each holds frameSize bytes of mark.
func receiveFrames(conn net.Conn, mark byte) error {
	for index := range frameCount {
		var length [4]byte
		if _, err := io.ReadFull(conn, length[:]); err != nil {
			return err
		}
		body := make([]byte, binary.BigEndian.Uint32(length[:]))
		if _, err := io.ReadFull(conn, body); err != nil {
			return err
		}
		if len(body) != frameSize || !bytes.Equal(body, bytes.Repeat([]byte{mark}, frameSize)) {
			return fmt.Errorf("frame %d holds %d bytes that are not all %q", index, len(body), mark)
		}
	}
	return nil
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
func TestTheEndpointPipeCarriesFramesBothWaysAtOnce(t *testing.T) {
	_, _, client, conn := listenForTest(t, "test-frames")
	results := make(chan error, 4)
	go func() { results <- sendFrames(client, 'c') }()
	go func() { results <- sendFrames(conn, 'h') }()
	go func() { results <- receiveFrames(conn, 'c') }()
	go func() { results <- receiveFrames(client, 'h') }()
	deadline := time.After(30 * time.Second)
	for range 4 {
		select {
		case err := <-results:
			if err != nil {
				t.Fatal(err)
			}
		case <-deadline:
			t.Fatal("the frames of the two directions did not pass within 30 s")
		}
	}
}

// contract: platform.windows.endpoint.pipe-allows-only-the-current-user
func TestTheEndpointPipeAllowsOnlyTheCurrentUser(t *testing.T) {
	_, _, client, _ := listenForTest(t, "test-access")
	handle := windows.Handle(client.(interface{ Fd() uintptr }).Fd())
	descriptor, err := windows.GetSecurityInfo(handle, windows.SE_KERNEL_OBJECT, windows.DACL_SECURITY_INFORMATION)
	if err != nil {
		t.Fatal(err)
	}
	control, _, err := descriptor.Control()
	if err != nil {
		t.Fatal(err)
	}
	if control&windows.SE_DACL_PROTECTED == 0 {
		t.Fatalf("the DACL of %s is not protected", descriptor)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil || dacl == nil {
		t.Fatalf("DACL = %v, %v; want a DACL", dacl, err)
	}
	user, err := windows.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		t.Fatal(err)
	}
	if dacl.AceCount != 1 {
		t.Fatalf("the DACL %s has %d entries; want one", descriptor, dacl.AceCount)
	}
	var ace *windows.ACCESS_ALLOWED_ACE
	if err := windows.GetAce(dacl, 0, &ace); err != nil {
		t.Fatal(err)
	}
	sid := (*windows.SID)(unsafe.Pointer(&ace.SidStart))
	if ace.Header.AceType != windows.ACCESS_ALLOWED_ACE_TYPE || !sid.Equals(user.User.Sid) {
		t.Fatalf("the entry of %s is type %d for %s; want an allowed entry for %s", descriptor, ace.Header.AceType, sid, user.User.Sid)
	}
}

// contract: platform.windows.endpoint.pipe-allows-only-the-current-user
func TestASecondEndpointOfTheSameNameIsRefused(t *testing.T) {
	listenForTest(t, "test-twice")
	if listener, _, err := (implementation{}).Listen(t.TempDir(), "test-twice"); err == nil {
		listener.Close()
		t.Fatal("a second listener of the same pipe name was created")
	}
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
func TestClosingEndsTheReadAndKeepsTheWrittenBytes(t *testing.T) {
	_, _, client, conn := listenForTest(t, "test-close")
	read := make(chan error, 1)
	go func() {
		buffer := make([]byte, 16)
		_, err := conn.Read(buffer)
		read <- err
	}()
	if _, err := conn.Write([]byte("last")); err != nil {
		t.Fatal(err)
	}
	if err := conn.Close(); err != nil {
		t.Fatal(err)
	}
	select {
	case err := <-read:
		if err == nil {
			t.Fatal("the read after the close returned bytes")
		}
	case <-time.After(5 * time.Second):
		t.Fatal("the close did not end the read")
	}
	// The client reads the bytes that the host wrote before the close, then the end of the stream.
	received, err := io.ReadAll(client)
	if err != nil || string(received) != "last" {
		t.Fatalf("the client read %q, %v; want the bytes before the close", received, err)
	}
}

// contract: platform.windows.endpoint.pipe-carries-frames-both-ways
func TestClosingTheListenerEndsTheAccept(t *testing.T) {
	listener, _, err := implementation{}.Listen(t.TempDir(), "test-remove")
	if err != nil {
		t.Fatal(err)
	}
	accepted := make(chan error, 1)
	go func() {
		conn, err := listener.Accept()
		if err == nil {
			conn.Close()
		}
		accepted <- err
	}()
	if err := listener.Close(); err != nil {
		t.Fatal(err)
	}
	select {
	case err := <-accepted:
		if err == nil {
			t.Fatal("the accept after the close returned a connection")
		}
	case <-time.After(5 * time.Second):
		t.Fatal("the close did not end the accept")
	}
}

// contract: sidecars.process-identity.reads-the-peer-process-from-the-socket
func TestPeerProcessIsTheProcessThatConnected(t *testing.T) {
	_, _, _, conn := listenForTest(t, "test-peer")
	pid, err := implementation{}.PeerProcess(conn)
	if err != nil || pid != os.Getpid() {
		t.Fatalf("PeerProcess = %d, %v; want %d", pid, err, os.Getpid())
	}
}

// contract: sidecars.process-identity.reads-the-parent-and-the-start-time
func TestProcessEntryReadsTheParentOfAProcess(t *testing.T) {
	before := time.Now().UnixMilli()
	child := exec.Command(os.Getenv("ComSpec"), "/c", "pause")
	stdin, err := child.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	entry, found, err := implementation{}.ProcessEntry(child.Process.Pid)
	after := time.Now().UnixMilli()
	stdin.Close()
	if waitErr := child.Wait(); waitErr != nil {
		t.Error(waitErr)
	}
	if err != nil || !found || entry.Parent != os.Getpid() {
		t.Fatalf("ProcessEntry = %+v, %v, %v; want the parent %d", entry, found, err, os.Getpid())
	}
	// The creation time is a reading of the system time, which can advance in steps of 15.6 ms, the default interval of the
	// timer interrupt, so it can be up to one step before the earlier reading of the test.
	if entry.Started < before-16 || entry.Started > after {
		t.Fatalf("started %d is not between %d and %d", entry.Started, before, after)
	}
	if _, found, err := (implementation{}).ProcessEntry(0); err != nil || found {
		t.Fatalf("ProcessEntry(0) = %v, %v; want not found", found, err)
	}
}

// systemProcess is the process number of the System process of Windows, which runs as the account SYSTEM on every Windows.
const systemProcess = 4

// contract: sidecars.process-identity.reads-the-parent-and-the-start-time
func TestProcessEntryReadsAProcessOfAnotherUser(t *testing.T) {
	entry, found, err := implementation{}.ProcessEntry(systemProcess)
	if err != nil || !found || entry.Parent != 0 || entry.Started <= 0 || entry.Started > time.Now().UnixMilli() {
		t.Fatalf("ProcessEntry(%d) = %+v, %v, %v; want the System process, without a parent, started before now", systemProcess, entry, found, err)
	}
}

// contract: platform.windows.pipe.read-available-takes-what-the-pipe-holds
func TestReadAvailableTakesWhatThePipeHolds(t *testing.T) {
	reader, writer, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	defer reader.Close()
	if _, err := writer.Write([]byte("held")); err != nil {
		t.Fatal(err)
	}
	buffer := make([]byte, 16)
	if n, err := (implementation{}).ReadAvailable(reader, buffer); err != nil || string(buffer[:n]) != "held" {
		t.Fatalf("ReadAvailable = %q, %v; want the bytes that the pipe holds", buffer[:n], err)
	}
	if n, err := (implementation{}).ReadAvailable(reader, buffer); n != 0 || err != io.EOF {
		t.Fatalf("ReadAvailable of an empty pipe = %d, %v; want io.EOF", n, err)
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	if n, err := (implementation{}).ReadAvailable(reader, buffer); n != 0 || err != io.EOF {
		t.Fatalf("ReadAvailable of a closed pipe = %d, %v; want io.EOF", n, err)
	}
}
