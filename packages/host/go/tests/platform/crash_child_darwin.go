//go:build darwin

package platform

import (
	"os"
	"strings"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/tests/platform/darwin/standalone"
)

// CrashChild is a child that a test starts to crash on purpose.
type CrashChild struct{ handle uintptr }

// SpawnCrashChild starts executable with arguments and the NAME=VALUE entry environment added to the inherited environment; its
// standard output and standard error go to output. A test service answers the crash exceptions of the child
// (sp_host_test_spawn_handled_crash), so the system writes no crash report for them.
func SpawnCrashChild(executable string, arguments []string, environment string, output *os.File) (*CrashChild, error) {
	_, handle, err := standalone.SpawnHandledCrashChild(executable, strings.Join(arguments, "\n"), environment, output)
	if err != nil {
		return nil, err
	}
	return &CrashChild{handle: handle}, nil
}

// Wait waits for the child to end and returns its wait status and the number of crash exceptions that the test service answered.
func (child *CrashChild) Wait() (syscall.WaitStatus, int, error) {
	status, handled, err := standalone.WaitHandledCrashChild(child.handle)
	return syscall.WaitStatus(status), handled, err
}

// AbortSelf ends the calling process by SIGABRT, which the Go runtime raises again under the traceback mode crash, so the system
// writes a crash report of the process. It returns only the error of the signal.
func AbortSelf() error {
	return syscall.Kill(os.Getpid(), syscall.SIGABRT)
}

// EndedBySystemCrash reports whether status is the end of a Go process by the system crash of a fatal error: the signal SIGABRT,
// which the Go runtime raises under the traceback mode crash.
func EndedBySystemCrash(status syscall.WaitStatus) bool {
	return status.Signaled() && status.Signal() == syscall.SIGABRT
}
