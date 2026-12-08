//go:build darwin

package darwin

import (
	"errors"
	"syscall"

	"sokprocesswait/platform"
)

func init() { platform.Register(runs) }

// runs tells whether the process pid runs: the signal 0 reaches a process that exists, and ESRCH names one that does not.
func runs(pid int) (bool, error) {
	err := syscall.Kill(pid, 0)
	if errors.Is(err, syscall.ESRCH) {
		return false, nil
	}
	return err == nil || errors.Is(err, syscall.EPERM), nil
}
