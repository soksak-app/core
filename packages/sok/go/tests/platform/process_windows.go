// Package platform gives the checks of sok the file lock and the signals of their operating system. Windows sends no signal to
// a process.
package platform

import (
	"errors"
	"math"
	"os"
	"syscall"

	sys "golang.org/x/sys/windows"
)

// lockOffset is the one byte of the process lock (docs/spec/endpoint.md#discovery).
const lockOffset = math.MaxInt64 - 1

// HoldLock takes the exclusive LockFileEx of the byte of the process lock without waiting, the lock that a live owner of the
// configuration directory holds.
func HoldLock(file *os.File) error {
	overlapped := sys.Overlapped{Offset: uint32(lockOffset & 0xFFFFFFFF), OffsetHigh: uint32(lockOffset >> 32)}
	return sys.LockFileEx(sys.Handle(file.Fd()), sys.LOCKFILE_EXCLUSIVE_LOCK|sys.LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &overlapped)
}

// SignalSelf fails: Windows sends no signal to a process.
func SignalSelf(syscall.Signal) error {
	return errors.New("a signal to a process is not supported on windows")
}
