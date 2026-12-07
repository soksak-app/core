//go:build linux

package platform

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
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

// ChildProcesses returns the processes whose parent is this process, read from the process table of /proc: the fourth field of
// /proc/<pid>/stat is the parent (proc(5)).
func ChildProcesses() ([]int, error) {
	own := strconv.Itoa(os.Getpid())
	entries, err := os.ReadDir("/proc")
	if err != nil {
		return nil, fmt.Errorf("/proc cannot be read: %w", err)
	}
	var children []int
	for _, entry := range entries {
		pid, err := strconv.Atoi(entry.Name())
		if err != nil {
			// A name that is no number names no process: /proc also holds the files of the system.
			continue
		}
		stat, err := os.ReadFile(filepath.Join("/proc", entry.Name(), "stat"))
		// A process that ended after the read of the folder has no stat file.
		if errors.Is(err, os.ErrNotExist) || errors.Is(err, syscall.ESRCH) {
			continue
		}
		if err != nil {
			return nil, err
		}
		end := strings.LastIndexByte(string(stat), ')')
		if end < 0 {
			return nil, fmt.Errorf("/proc/%d/stat holds no name: %s", pid, stat)
		}
		fields := strings.Fields(string(stat[end+1:]))
		if len(fields) < 2 {
			return nil, fmt.Errorf("/proc/%d/stat holds no parent: %s", pid, stat)
		}
		if fields[1] == own {
			children = append(children, pid)
		}
	}
	return children, nil
}
