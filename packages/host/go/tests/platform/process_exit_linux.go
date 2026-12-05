//go:build linux

package platform

import (
	"errors"
	"fmt"
	"syscall"

	"golang.org/x/sys/unix"
)

// WaitProcessExit waits for the exit of the process pid through a pidfd, which becomes readable when the process exits and does
// not reap it; a process that already ended is refused by pidfd_open with ESRCH. A signal of the Go runtime, such as the
// preemption signal, interrupts the wait with EINTR, and the wait starts again, because the process has not ended.
func WaitProcessExit(pid int) error {
	fd, err := unix.PidfdOpen(pid, 0)
	if errors.Is(err, syscall.ESRCH) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("watch the exit of %d: %w", pid, err)
	}
	defer unix.Close(fd)
	for {
		_, err := unix.Poll([]unix.PollFd{{Fd: int32(fd), Events: unix.POLLIN}}, -1)
		if errors.Is(err, syscall.EINTR) {
			continue
		}
		if err != nil {
			return fmt.Errorf("watch the exit of %d: %w", pid, err)
		}
		return nil
	}
}
