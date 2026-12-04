//go:build windows

package windows

import (
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"

	"github.com/Microsoft/go-winio"
)

// contract: platform.private.answers-by-its-implementation
func TestKeyNamesWindowsAndTheArchitecture(t *testing.T) {
	key, err := selectedPlatform(t).Key()
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]string{"amd64": "windows-x64", "arm64": "windows-arm64"}[runtime.GOARCH]
	if key != want {
		t.Fatalf("platform key %q, want %q", key, want)
	}
}

// contract: platform.private.answers-by-its-implementation
func TestMonotonicNanosAdvances(t *testing.T) {
	first, err := selectedPlatform(t).MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	time.Sleep(20 * time.Millisecond)
	second, err := selectedPlatform(t).MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if first == 0 || second < first+10_000_000 {
		t.Fatalf("monotonic clock read %d and then %d after 20 ms", first, second)
	}
}

// contract: endpoint.process.lock-mode-0600
func TestALockExcludesAnotherOpenFileUntilItsClose(t *testing.T) {
	path := filepath.Join(t.TempDir(), "index.idx")
	current := selectedPlatform(t)
	holder, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := current.LockFile(holder); err != nil {
		t.Fatal(err)
	}
	other, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer other.Close()
	locked, err := current.TryLockFile(other)
	if err != nil || locked {
		t.Fatalf("a second open file took the held lock: locked %v, error %v", locked, err)
	}
	waited := make(chan error, 1)
	go func() { waited <- current.LockFile(other) }()
	select {
	case err := <-waited:
		t.Fatalf("the wait for the held lock ended before its release: %v", err)
	case <-time.After(100 * time.Millisecond):
	}
	if err := holder.Close(); err != nil {
		t.Fatal(err)
	}
	if err := <-waited; err != nil {
		t.Fatalf("the wait for the released lock: %v", err)
	}
}

// contract: endpoint.process.lock-mode-0600
func TestAHeldProcessLockKeepsItsOwnerReadable(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	current := selectedPlatform(t)
	holder, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer holder.Close()
	if locked, err := current.TryLockFile(holder); err != nil || !locked {
		t.Fatalf("the first lock: locked %v, error %v", locked, err)
	}
	if _, err := holder.WriteString(`{"pid":1}`); err != nil {
		t.Fatal(err)
	}
	other, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer other.Close()
	if locked, err := current.TryLockFile(other); err != nil || locked {
		t.Fatalf("a second open file took the held process lock: locked %v, error %v", locked, err)
	}
	data, err := os.ReadFile(path)
	if err != nil || string(data) != `{"pid":1}` {
		t.Fatalf("the owner of the held lock reads %q, %v", data, err)
	}
}

// contract: platform.private.answers-by-its-implementation
func TestTheTemporaryFolderIsOnAWritableVolume(t *testing.T) {
	readOnly, err := selectedPlatform(t).ReadOnlyVolume(t.TempDir())
	if err != nil || readOnly {
		t.Fatalf("the temporary folder: read-only %v, error %v", readOnly, err)
	}
}

// The sok connects to the named pipe of the endpoint: endpoint.json of Windows has the transport pipe, and the connection carries
// the bytes of both ends.
// contract: platform.private.answers-by-its-implementation
func TestTheEndpointConnectionIsTheNamedPipe(t *testing.T) {
	current := selectedPlatform(t)
	if transport, connections := current.EndpointTransport(); transport != "pipe" || connections != "named pipes" {
		t.Fatalf("EndpointTransport() = %s, %s; want pipe, named pipes", transport, connections)
	}
	name := fmt.Sprintf(`\\.\pipe\soksak-sok-test-connection-%d`, os.Getpid())
	listener, err := winio.ListenPipe(name, nil)
	if err != nil {
		t.Fatal(err)
	}
	served := make(chan error, 1)
	go func() {
		conn, err := listener.Accept()
		if err != nil {
			served <- err
			return
		}
		defer conn.Close()
		request := make([]byte, 4)
		if _, err := io.ReadFull(conn, request); err != nil {
			served <- err
			return
		}
		if string(request) != "ping" {
			served <- fmt.Errorf("the server read %q, want ping", request)
			return
		}
		_, err = conn.Write([]byte("pong"))
		served <- err
	}()
	t.Cleanup(func() { listener.Close() })
	conn, err := current.DialEndpoint(name)
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	if _, err := conn.Write([]byte("ping")); err != nil {
		t.Fatal(err)
	}
	answer := make([]byte, 4)
	if _, err := io.ReadFull(conn, answer); err != nil || string(answer) != "pong" {
		t.Fatalf("the client read %q, %v; want pong", answer, err)
	}
	if err := <-served; err != nil {
		t.Fatal(err)
	}
}
