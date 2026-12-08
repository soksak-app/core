//go:build !darwin && !linux && !windows

package platform

import (
	"fmt"
	"runtime"
)

// WaitProcessExit answers that the wait for the exit of a process is not implemented on this operating system.
func WaitProcessExit(int) error {
	return fmt.Errorf("the wait for the exit of a process is not implemented on %s", runtime.GOOS)
}
