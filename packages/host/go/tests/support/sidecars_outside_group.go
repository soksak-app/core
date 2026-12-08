package support

import (
	"encoding/json"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// CheckASidecarThatExitsFailsWhileAProcessOutsideItsGroupKeepsTheOutput checks that a process that left the process group of
// the sidecar and keeps its output open does not hold the end of the sidecar (docs/spec/sidecars.md#declaration-and-startup).
// The first process of the fixture exits only after the second one left the group: it reads its end of a pipe whose write end
// the second process closes after setsid. Without that order the fixture could read the request and exit while the second
// process was still in the group, the end of the group killed it before it wrote its process id, and the check waited for that
// id. A process of a group cannot leave the job of its group on Windows, so the tests of macOS and Linux call it from
// platform/<os>/system.
func CheckASidecarThatExitsFailsWhileAProcessOutsideItsGroupKeepsTheOutput(t *testing.T) {
	t.Helper()
	directory := t.TempDir()
	hold := testFifo(t, directory, "hold")
	if err := hold.Hold(); err != nil {
		t.Fatal(err)
	}
	fifo := testFifo(t, directory, "child")
	sidecars := FixtureSidecars(t, directory, "record-pid "+filepath.Join(directory, "pid")+"\ndetached "+hold.Path()+" "+fifo.Path()+"\nskip-line\nexit 3\n")
	owner := NewSidecarRecorder(t, "/projects/a")
	if err := owner.Send(sidecars, EchoSidecar, "s1", json.RawMessage(`{"operation":"open"}`)); err != nil {
		t.Fatal(err)
	}
	data, err := fifo.ReadAll()
	if err != nil {
		t.Fatal(err)
	}
	child, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil || child <= 0 {
		t.Fatalf("the fixture wrote %q as a process id: %v", data, err)
	}
	t.Cleanup(func() {
		if err := testplatform.KillProcess(child); err != nil {
			t.Error(err)
		}
	})
	failure := owner.Failure(t)
	if failure.Surface != "s1" || failure.Reason != "output closed: exit status 3" {
		t.Fatalf("failure = %+v, want output closed: exit status 3", failure)
	}
}

// testFifo makes the FIFO name of the check in directory, which closes at the end of the check.
func testFifo(t *testing.T, directory, name string) *testplatform.Fifo {
	t.Helper()
	fifo, err := testplatform.NewFifo(directory, name)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := fifo.Close(); err != nil {
			t.Error(err)
		}
	})
	return fifo
}
