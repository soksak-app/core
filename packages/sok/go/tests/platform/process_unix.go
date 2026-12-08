//go:build !windows

// Package platform gives the checks of sok the advisory lock and the interrupt of their operating system.
package platform

import (
	"os"
	"os/exec"
	"syscall"
)

// HoldLock takes the advisory lock of the open file, as a live owner of the configuration directory holds it.
func HoldLock(file *os.File) error {
	return syscall.Flock(int(file.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
}

// PrepareInterrupt prepares nothing: Interrupt sends its signal to the process alone.
func PrepareInterrupt(*exec.Cmd) {}

// Interrupt sends SIGINT to process.
func Interrupt(process *os.Process) error { return process.Signal(syscall.SIGINT) }

// ByteEnvironment is nil: a value of the environment is bytes, so it can hold bytes that are not UTF-8.
func ByteEnvironment() error { return nil }

// ProcessReplacement is nil: a process replaces itself with another program (execve).
func ProcessReplacement() error { return nil }

// ClosedFileError is EBADF, the error of a call on a closed file.
func ClosedFileError() error { return syscall.EBADF }
