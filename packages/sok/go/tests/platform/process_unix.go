//go:build !windows

// Package platform gives the checks of sok the advisory lock and the signals of their operating system.
package platform

import (
	"os"
	"syscall"
)

// HoldLock takes the advisory lock of the open file, as a live owner of the configuration directory holds it.
func HoldLock(file *os.File) error {
	return syscall.Flock(int(file.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
}

// SignalSelf sends signal to the process of the test.
func SignalSelf(signal syscall.Signal) error {
	return syscall.Kill(os.Getpid(), signal)
}

// Signals is nil: the test sends a signal to a process.
func Signals() error { return nil }

// ByteEnvironment is nil: a value of the environment is bytes, so it can hold bytes that are not UTF-8.
func ByteEnvironment() error { return nil }

// ScriptFixtures is nil: /bin/sh runs a fixture program that is a script of sh.
func ScriptFixtures() error { return nil }

// ProcessReplacement is nil: a process replaces itself with another program (execve).
func ProcessReplacement() error { return nil }

// FileSizeLimit is nil: a shell sets the file size limit of a process (ulimit -f), past which a write fails with EFBIG.
func FileSizeLimit() error { return nil }

// ClosedFileError is EBADF, the error of a call on a closed file.
func ClosedFileError() error { return syscall.EBADF }
