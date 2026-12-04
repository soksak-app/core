//go:build windows

package windows

import (
	"os"
	"strings"
	"testing"
	"time"
)

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
func TestAnEndedServiceProcessDoesNotExist(t *testing.T) {
	// The test holds the handle of the child after its end, so the process object stays until the test ends; an ended process
	// must not exist, so the decision to discard a stale endpoint and respawn is not blocked by it.
	child, input := startChild(t)
	if err := input.Close(); err != nil {
		t.Fatal(err)
	}
	current := selectedPlatform(t)
	if err := current.WaitProcessEnd(child.Process.Pid); err != nil {
		t.Fatalf("the child did not end: %v", err)
	}
	exists, err := current.ServiceProcessExists(child.Process.Pid, time.Now())
	if err != nil {
		t.Fatalf("inspect the ended child: %v", err)
	}
	if exists {
		t.Fatal("a process that ended must not exist after its end")
	}
	if err := current.ProcessRunning(child.Process.Pid); err == nil || !strings.Contains(err.Error(), "is not running") {
		t.Fatalf("process check of the ended child returned %v", err)
	}
	if err := child.Wait(); err != nil {
		t.Fatalf("child: %v", err)
	}
}

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
func TestALiveServiceProcessExistsUntilAnotherStartedAfterThePublication(t *testing.T) {
	current := selectedPlatform(t)
	if err := current.ProcessRunning(os.Getpid()); err != nil {
		t.Fatalf("process check of the test process: %v", err)
	}
	exists, err := current.ServiceProcessExists(os.Getpid(), time.Now())
	if err != nil || !exists {
		t.Fatalf("the live test process published before now: exists %v, error %v", exists, err)
	}
	exists, err = current.ServiceProcessExists(os.Getpid(), time.Now().Add(-24*365*time.Hour))
	if err != nil || exists {
		t.Fatalf("a process that started after the publication received its pid later: exists %v, error %v", exists, err)
	}
	pid := endedChild(t)
	exists, err = current.ServiceProcessExists(pid, time.Now())
	if err != nil || exists {
		t.Fatalf("the pid of a process that ended and was released: exists %v, error %v", exists, err)
	}
}
