//go:build unix

package unix

import (
	"os"
	"os/exec"
	"syscall"
	"testing"

	// The layer of each Unix system registers itself in an init that builds only on that system.
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// A SIGTERM that sok receives while the platform waits ends the wait. Windows has no SIGTERM that one program sends to another
// process, so the case runs on macOS and Linux; the interrupt case runs on every system (tests/process_wait_test.go).
// contract: cli.process-wait.signal-ends-the-wait
func TestProcessWaitEndsByATerminationSignal(t *testing.T) {
	support.CheckProcessWaitEndsBySignal(t, "TestProcessWaitEndsByATerminationSignal", func(*exec.Cmd) {},
		func(process *os.Process) error { return process.Signal(syscall.SIGTERM) }, "SIGTERM")
}
