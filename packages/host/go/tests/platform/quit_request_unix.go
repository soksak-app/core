//go:build !windows

package platform

import (
	"os"
	"os/exec"
	"syscall"
)

// PrepareQuitRequest prepares command, a child application that a test starts, for RequestQuit: nothing on macOS and Linux, where
// a signal reaches a single process.
func PrepareQuitRequest(*exec.Cmd) {}

// RequestQuit asks the running application process to quit as the system asks it: with SIGTERM, which the host receives as a
// termination signal (docs/spec/hosts.md#platform-interface).
func RequestQuit(process *os.Process) error { return process.Signal(syscall.SIGTERM) }

// QuitRequestSignal is the number of the signal of RequestQuit: SIGTERM.
const QuitRequestSignal = int(syscall.SIGTERM)

// EndedByQuitRequest reports whether the process ended by the default action of the signal of RequestQuit.
func EndedByQuitRequest(state *os.ProcessState) bool {
	status, ok := state.Sys().(syscall.WaitStatus)
	return ok && status.Signaled() && status.Signal() == syscall.SIGTERM
}
