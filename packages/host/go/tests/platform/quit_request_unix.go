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
