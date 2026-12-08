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

// Signals is the reason that a test sends no signal: Windows sends no signal to a process.
func Signals() error { return errors.New("windows sends no signal to a process") }

// ByteEnvironment is the reason that a test sets no value of the environment that is not UTF-8: Windows keeps the environment as
// UTF-16 text, which holds no such value.
func ByteEnvironment() error {
	return errors.New("windows keeps the environment as utf-16 text, which holds no value that is not utf-8")
}

// ScriptFixtures is the reason that a test runs no fixture program that is a script of sh: a plain Windows has no /bin/sh.
func ScriptFixtures() error {
	return errors.New("the fixture program is a script of sh, and a plain windows has no /bin/sh")
}

// ProcessReplacement is the reason that a test hands no command to another sok: the replacement of a process is not implemented on
// windows (docs/spec/cli.md#operating-systems).
func ProcessReplacement() error {
	return errors.New("process replacement is not implemented on windows")
}

// FileSizeLimit is the reason that a test sets no file size limit: Windows has no file size limit of a process.
func FileSizeLimit() error { return errors.New("windows has no file size limit of a process") }

// ClosedFileError is ERROR_INVALID_HANDLE, the error of a call on a closed file.
func ClosedFileError() error { return sys.ERROR_INVALID_HANDLE }
