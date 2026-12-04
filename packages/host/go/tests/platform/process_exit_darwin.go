//go:build darwin

package platform

import (
	"errors"
	"fmt"
	"syscall"

	"golang.org/x/sys/unix"
)

// WaitProcessExit waits for the exit of the process pid through the process exit event of kqueue; a process that already ended is
// refused by the registration with ESRCH. A signal of the Go runtime, such as the preemption signal, interrupts the wait with
// EINTR, and the wait starts again, because the process has not ended.
func WaitProcessExit(pid int) error {
	queue, err := unix.Kqueue()
	if err != nil {
		return err
	}
	defer unix.Close(queue)
	change := unix.Kevent_t{Ident: uint64(pid), Filter: unix.EVFILT_PROC, Flags: unix.EV_ADD | unix.EV_ONESHOT, Fflags: unix.NOTE_EXIT}
	events := make([]unix.Kevent_t, 1)
	for {
		_, err := unix.Kevent(queue, []unix.Kevent_t{change}, events, nil)
		if errors.Is(err, syscall.EINTR) {
			continue
		}
		if err != nil && !errors.Is(err, syscall.ESRCH) {
			return fmt.Errorf("watch the exit of %d: %w", pid, err)
		}
		return nil
	}
}
