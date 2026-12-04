//go:build linux

package linux

import (
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"runtime"
	"syscall"
	"time"

	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

type linux struct{}

func init() { platform.Register(linux{}) }

// ProcessRunning checks with signal 0 whether the process exists. A process of another user (EPERM) is also running.
func (linux) ProcessRunning(pid int) error {
	if err := syscall.Kill(pid, 0); err != nil && !errors.Is(err, syscall.EPERM) {
		return fmt.Errorf("process %d is not running: %w", pid, err)
	}
	return nil
}

// Key is the release key of Linux.
func (linux) Key() (string, error) {
	switch runtime.GOARCH {
	case "arm64":
		return "linux-arm64", nil
	case "amd64":
		return "linux-x64", nil
	}
	return "", fmt.Errorf("linux/%s has no platform key", runtime.GOARCH)
}

// WaitProcessEnd waits on a pidfd of the process, which poll reports readable when the process ends, also while it stays a
// zombie, so no timer asks whether it ended. It takes no time limit: the wait ends by the end of the process, or at once when
// the process is absent, for which pidfd_open answers ESRCH.
func (linux) WaitProcessEnd(pid int) (err error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return nil
	}
	process, err := unix.PidfdOpen(pid, 0)
	if errors.Is(err, unix.ESRCH) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("cannot wait for process %d: pidfd_open: %w", pid, err)
	}
	defer func() {
		if closeErr := unix.Close(process); closeErr != nil && err == nil {
			err = fmt.Errorf("cannot wait for process %d: close the pidfd: %w", pid, closeErr)
		}
	}()
	descriptors := []unix.PollFd{{Fd: int32(process), Events: unix.POLLIN}}
	for {
		// A timeout of -1 waits for the end of the process.
		_, err := unix.Poll(descriptors, -1)
		switch {
		case errors.Is(err, unix.EINTR):
			continue
		case err != nil:
			return fmt.Errorf("cannot wait for process %d: poll: %w", pid, err)
		}
		return nil
	}
}

func (linux) ServiceProcessExists(int, time.Time) (bool, error) {
	return false, errors.New("service process inspection is not implemented on linux")
}

// MonotonicNanos reads CLOCK_MONOTONIC.
func (linux) MonotonicNanos() (uint64, error) {
	var now unix.Timespec
	if err := unix.ClockGettime(unix.CLOCK_MONOTONIC, &now); err != nil {
		return 0, fmt.Errorf("the monotonic clock cannot be read: %w", err)
	}
	return uint64(now.Sec)*1_000_000_000 + uint64(now.Nsec), nil
}

// TryLockFile takes flock(LOCK_EX|LOCK_NB) on the file, the lock that the host takes. A lock held by another open file is
// reported as false, not as an error.
func (linux) TryLockFile(file *os.File) (bool, error) {
	err := unix.Flock(int(file.Fd()), unix.LOCK_EX|unix.LOCK_NB)
	if errors.Is(err, unix.EWOULDBLOCK) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("%s cannot be locked: %w", file.Name(), err)
	}
	return true, nil
}

// LockFile takes flock(LOCK_EX) on the file, which excludes the other open files of the same file in every process.
func (linux) LockFile(file *os.File) error {
	if err := unix.Flock(int(file.Fd()), unix.LOCK_EX); err != nil {
		return fmt.Errorf("%s cannot be locked: %w", file.Name(), err)
	}
	return nil
}

// PrepareLogDirectory creates the missing event-log directories with private access and restricts the final directory to mode 0700.
func (linux) PrepareLogDirectory(path string) error {
	if err := os.MkdirAll(path, 0o700); err != nil {
		return err
	}
	return os.Chmod(path, 0o700)
}

// CreateLogFile creates a new event-log file for appending with private access (mode 0600).
func (linux) CreateLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_APPEND|os.O_WRONLY, 0o600)
}

// AppendLogFile opens an event-log file for appending, creating it with private access when absent.
func (linux) AppendLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
}

// OpenProcessLockFile opens or creates the configuration ownership lock with private access (mode 0600).
func (linux) OpenProcessLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

func (linux) OpenAgentSetupLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE|unix.O_NOFOLLOW|unix.O_NONBLOCK, 0o600)
}

// ReadOnlyVolume reads the flags of the file system of the path; MS_RDONLY has the value of the kernel's ST_RDONLY, which the
// package unix does not define.
func (linux) ReadOnlyVolume(path string) (bool, error) {
	var stat unix.Statfs_t
	if err := unix.Statfs(path, &stat); err != nil {
		return false, &os.PathError{Op: "statfs", Path: path, Err: err}
	}
	return stat.Flags&unix.MS_RDONLY != 0, nil
}

// RegisteredSok accepts every sok: Linux has no application bundle, so the running sok is registered as it is.
func (linux) RegisteredSok(string) error { return nil }

// ReplaceProcess runs execve.
func (linux) ReplaceProcess(path string, args, env []string) error {
	return unix.Exec(path, args, env)
}

// UserPath is nil: the login shells of Linux read the startup files that the user PATH registration edits.
func (linux) UserPath() error { return nil }

// UserConfigFolder is the folder of the user configuration of the XDG Base Directory Specification: XDG_CONFIG_HOME of the login
// shell when it is an absolute path, else ~/.config.
func (linux) UserConfigFolder(home string, variables map[string]string) (string, error) {
	if folder := variables["XDG_CONFIG_HOME"]; filepath.IsAbs(folder) {
		return folder, nil
	}
	// default: the specification ignores an XDG_CONFIG_HOME that is missing, empty or relative.
	return filepath.Join(home, ".config"), nil
}
