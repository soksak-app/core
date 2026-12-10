//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// startReader starts a shell that runs until its standard input closes, and answers the close of its input.
func startReader(t *testing.T) (*exec.Cmd, func()) {
	t.Helper()
	service := exec.Command("/bin/sh", "-c", "cat >/dev/null")
	input, err := service.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := service.Start(); err != nil {
		t.Fatal(err)
	}
	return service, func() {
		if err := input.Close(); err != nil {
			t.Errorf("close the input of the service: %v", err)
		}
	}
}

// endedPid answers the number of a process that ended and was reaped.
func endedPid(t *testing.T) int {
	t.Helper()
	service := exec.Command("/bin/sh", "-c", "exit 0")
	if err := service.Run(); err != nil {
		t.Fatal(err)
	}
	return service.Process.Pid
}

type waitAnswer struct {
	ended bool
	err   error
}

// The wait for a service process answers its end, also while the process stays a zombie that no wait reaped
// (docs/spec/persistent-services.md#updates).
// contract: platform.darwin.service-process-wait-answers-its-end
func TestTheWaitForAServiceProcessAnswersItsEnd(t *testing.T) {
	service, end := startReader(t)
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, make(chan struct{}))
		answer <- waitAnswer{ended, err}
	}()
	end()
	if got := <-answer; !got.ended || got.err != nil {
		t.Errorf("wait: %v, %v, want true", got.ended, got.err)
	}
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}

// A process that does not exist has ended.
// contract: platform.darwin.missing-service-process-has-ended
func TestAServiceProcessThatDoesNotExistHasEnded(t *testing.T) {
	for _, pid := range []int{endedPid(t), 0} {
		if ended, err := (implementation{}).WaitServiceProcessEnd(pid, make(chan struct{})); !ended || err != nil {
			t.Errorf("%d: %v, %v, want true", pid, ended, err)
		}
	}
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal answers
// so at once.
// contract: platform.darwin.stop-ends-the-service-process-wait
func TestTheStopEndsTheWaitForAServiceProcess(t *testing.T) {
	service, end := startReader(t)
	stop := make(chan struct{})
	answer := make(chan waitAnswer, 1)
	go func() {
		ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop)
		answer <- waitAnswer{ended, err}
	}()
	close(stop)
	if got := <-answer; got.ended || got.err != nil {
		t.Errorf("stop during the wait: %v, %v, want false", got.ended, got.err)
	}
	if ended, err := (implementation{}).WaitServiceProcessEnd(service.Process.Pid, stop); ended || err != nil {
		t.Errorf("stopped signal: %v, %v, want false", ended, err)
	}
	end()
	if err := service.Wait(); err != nil {
		t.Fatal(err)
	}
}

// The endpoint socket lies in a directory of the user alone with the mode 0600, after the sockets that ended processes left are
// removed and the sockets of live processes are kept; a directory that others can open or that is a file is refused, and a socket
// path over the limit of a unix socket address is refused before the directory is made.
// contract: platform.darwin.endpoint-socket-is-private
func TestTheEndpointSocketIsPrivate(t *testing.T) {
	// t.TempDir names the folder after the test, which with the long per-user temporary folder of macOS passes the 103 byte limit of
	// a socket path, so the folder is a short one of the same temporary root.
	folder, err := os.MkdirTemp("", "ep")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.RemoveAll(folder) })
	directory := filepath.Join(folder, "sockets")
	if err := os.Mkdir(directory, 0700); err != nil {
		t.Fatal(err)
	}
	ended := filepath.Join(directory, fmt.Sprintf("test-%d.sock", endedPid(t)))
	// launchd, process 1, runs as long as the system, so its socket stays.
	live := filepath.Join(directory, "test-1.sock")
	for _, path := range []string{ended, live} {
		if err := os.WriteFile(path, nil, 0600); err != nil {
			t.Fatal(err)
		}
	}
	listener, endpoint, err := (implementation{}).Listen(directory, "test")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := listener.Close(); err != nil {
			t.Errorf("close the listener: %v", err)
		}
	})
	want := filepath.Join(directory, fmt.Sprintf("test-%d.sock", os.Getpid()))
	if endpoint.Transport != "unix" || endpoint.Address != want {
		t.Errorf("the endpoint is %+v, want the unix socket %s", endpoint, want)
	}
	if info, err := os.Stat(want); err != nil || info.Mode().Perm() != 0600 {
		t.Errorf("the socket is %v, %v, want the mode 0600", info, err)
	}
	if _, err := os.Stat(ended); !os.IsNotExist(err) {
		t.Errorf("the socket of an ended process stays: %v", err)
	}
	if _, err := os.Stat(live); err != nil {
		t.Errorf("the socket of a live process was removed: %v", err)
	}

	open := filepath.Join(folder, "open")
	if err := os.Mkdir(open, 0700); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(open, 0755); err != nil {
		t.Fatal(err)
	}
	if _, _, err := (implementation{}).Listen(open, "test"); err == nil || err.Error() != open+" has mode 755, want 700" {
		t.Errorf("a directory that others open answered %v", err)
	}
	file := filepath.Join(folder, "file")
	if err := os.WriteFile(file, nil, 0600); err != nil {
		t.Fatal(err)
	}
	if _, _, err := (implementation{}).Listen(file, "test"); err == nil || err.Error() != file+" is not a directory" {
		t.Errorf("a file answered %v", err)
	}
	long := filepath.Join(folder, strings.Repeat("d", 100))
	if _, _, err := (implementation{}).Listen(long, "test"); err == nil || !strings.Contains(err.Error(), "over the limit of 103 bytes of a unix socket address") {
		t.Errorf("a long socket path answered %v", err)
	}
	if _, err := os.Stat(long); !os.IsNotExist(err) {
		t.Errorf("a refused long socket path made its directory: %v", err)
	}
}
