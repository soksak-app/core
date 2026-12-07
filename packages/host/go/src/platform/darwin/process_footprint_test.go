//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"os/exec"
	"strings"
	"testing"
)

// The footprint of the test process is the ledgers of its task: the total and the internal part are above zero, the internal part
// is within the total and the resident size is above zero; the footprint of a process that no longer exists fails with the call
// task_name_for_pid and the pid.
// contract: platform.darwin.process-footprint-is-the-task-ledgers
func TestTheFootprintIsTheLedgersOfTheTask(t *testing.T) {
	footprint, err := (implementation{}).ProcessFootprint(os.Getpid())
	if err != nil {
		t.Fatal(err)
	}
	if footprint.Total == 0 || footprint.Internal == 0 || footprint.Internal > footprint.Total || footprint.Resident == 0 {
		t.Fatalf("the footprint of the test process is %+v", footprint)
	}
	child := exec.Command("/usr/bin/true")
	if err := child.Run(); err != nil {
		t.Fatalf("run /usr/bin/true: %v", err)
	}
	pid := child.Process.Pid
	want := fmt.Sprintf("task_name_for_pid for pid %d: kern_return ", pid)
	if _, err := (implementation{}).ProcessFootprint(pid); err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("the footprint of a process that no longer exists answered %v, want %q", err, want)
	}
}
