//go:build !darwin && !linux

package platform

import (
	"fmt"
	"os"
	"runtime"
	"syscall"
)

// CrashChild is a child that a test starts to crash on purpose.
type CrashChild struct{}

// SpawnCrashChild answers that a handled crash child is not implemented on this operating system.
func SpawnCrashChild(string, []string, string, *os.File) (*CrashChild, error) {
	return nil, fmt.Errorf("handled crash child is not implemented on %s", runtime.GOOS)
}

// Wait answers that a handled crash child is not implemented on this operating system.
func (*CrashChild) Wait() (syscall.WaitStatus, int, error) {
	return syscall.WaitStatus{}, 0, fmt.Errorf("handled crash child is not implemented on %s", runtime.GOOS)
}

// AbortSelf answers that the abort of the process by a signal is not implemented on this operating system.
func AbortSelf() error {
	return fmt.Errorf("abort of the process by a signal is not implemented on %s", runtime.GOOS)
}
