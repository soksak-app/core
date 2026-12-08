//go:build unix

package unix

// The checks of the socket directory and of the Unix socket of the endpoint (docs/spec/endpoint.md#transport). The endpoint of
// Windows is a named pipe, which is no file of a folder, so these checks hold on macOS and Linux.

import (
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
	"testing"

	// The host registers the platform of the system that platform.Current answers.
	_ "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// listen listens on the endpoint socket of the application name in directory through the platform of the host.
func listen(t *testing.T, directory, name string) (net.Listener, platform.Endpoint, error) {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return system.Listen(directory, name)
}

// endedProcess returns the number of an ended process: the test binary with endedVariable, which exits at once. The system
// keeps the number from a new process until the test ends (testplatform.StartEnded).
func endedProcess(t *testing.T) int {
	t.Helper()
	self, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	pid, release, err := testplatform.StartEnded(self, nil, append(os.Environ(), endedVariable+"=1"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := release(); err != nil {
			t.Error(err)
		}
	})
	return pid
}

// contract: endpoint.socket.private-modes
func TestEndpointFilesArePrivateToTheUser(t *testing.T) {
	sockets := filepath.Join(support.SocketParent(t), "sockets")
	listener, address, err := listen(t, sockets, "test-modes")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	for _, file := range []struct {
		path string
		mode os.FileMode
	}{{sockets, 0o700}, {address.Address, 0o600}} {
		stat, err := os.Stat(file.path)
		if err != nil {
			t.Fatal(err)
		}
		if stat.Mode().Perm() != file.mode {
			t.Fatalf("%s has the mode %v, want %v", file.path, stat.Mode().Perm(), file.mode)
		}
	}
}

// contract: endpoint.socket.sweeps-ended-process-sockets
func TestSocketsOfEndedProcessesAreRemoved(t *testing.T) {
	sockets := filepath.Join(support.SocketParent(t), "sockets")
	if err := os.Mkdir(sockets, 0700); err != nil {
		t.Fatal(err)
	}
	ended := filepath.Join(sockets, fmt.Sprintf("test-sweep-%d.sock", endedProcess(t)))
	running := filepath.Join(sockets, fmt.Sprintf("test-sweep-%d.sock", os.Getppid()))
	other := filepath.Join(sockets, fmt.Sprintf("test-other-%d.sock", endedProcess(t)))
	for _, path := range []string{ended, running, other} {
		if err := os.WriteFile(path, nil, 0600); err != nil {
			t.Fatal(err)
		}
	}
	listener, _, err := listen(t, sockets, "test-sweep")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	present := func(path string) bool {
		_, err := os.Stat(path)
		return err == nil
	}
	if present(ended) || !present(running) || !present(other) {
		t.Fatalf("ended %v, running %v, other application %v", present(ended), present(running), present(other))
	}
}

// contract: endpoint.socket.refuses-open-directory
func TestSocketDirectoryOpenToOthersIsRefused(t *testing.T) {
	sockets := filepath.Join(support.SocketParent(t), "sockets")
	if err := os.Mkdir(sockets, 0755); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(sockets, 0755); err != nil {
		t.Fatal(err)
	}
	_, _, err := listen(t, sockets, "test-open")
	if err == nil || !strings.Contains(err.Error(), "mode 755") {
		t.Fatalf("got %v, want a mode error", err)
	}
}

// contract: endpoint.socket.refuses-foreign-owner
func TestSocketDirectoryOfAnotherUserIsRefused(t *testing.T) {
	// The check looks at the owner before the permissions.
	foreign, err := testplatform.ForeignOwnerDirectory(support.SocketParent(t))
	if err != nil {
		t.Fatal(err)
	}
	_, _, err = listen(t, foreign, "test-owner")
	if err == nil || !strings.Contains(err.Error(), "belongs to another user") {
		t.Fatalf("got %v, want an owner error", err)
	}
}

// contract: endpoint.socket.refuses-non-directory
func TestSocketPathThatIsNotADirectoryIsRefused(t *testing.T) {
	parent := support.SocketParent(t)
	target := filepath.Join(parent, "target")
	if err := os.Mkdir(target, 0700); err != nil {
		t.Fatal(err)
	}
	sockets := filepath.Join(parent, "sockets")
	if err := os.Symlink(target, sockets); err != nil {
		t.Fatal(err)
	}
	_, _, err := listen(t, sockets, "test-link")
	if err == nil || !strings.Contains(err.Error(), "is not a directory") {
		t.Fatalf("got %v, want a kind error", err)
	}
}

// contract: endpoint.socket.path-over-limit
func TestSocketPathOverTheLimitIsRefused(t *testing.T) {
	sockets := filepath.Join(support.SocketParent(t), strings.Repeat("s", 120))
	address := filepath.Join(sockets, fmt.Sprintf("test-long-%d.sock", os.Getpid()))
	limit, err := testplatform.SocketPathLimit()
	if err != nil {
		t.Fatal(err)
	}
	_, _, err = listen(t, sockets, "test-long")
	want := fmt.Sprintf("endpoint socket path %s is %d bytes, over the limit of %d bytes of a unix socket address", address, len(address), limit)
	if err == nil || err.Error() != want {
		t.Fatalf("got %v, want %q", err, want)
	}
}
