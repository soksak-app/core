//go:build !windows

// Package platform gives the checks of sok the advisory lock and the interrupt of their operating system.
package platform

import (
	"os"
	"os/exec"
	"syscall"
	"testing"
)

// HoldLock takes the advisory lock of the open file, as a live owner of the configuration directory holds it.
func HoldLock(file *os.File) error {
	return syscall.Flock(int(file.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
}

// PrepareInterrupt prepares nothing: Interrupt sends its signal to the process alone.
func PrepareInterrupt(*exec.Cmd) {}

// Interrupt sends SIGINT to process.
func Interrupt(process *os.Process) error { return process.Signal(syscall.SIGINT) }

// SetNotUTF8Variable sets the variable name of the environment of the test until it ends to prefix, the bytes invalid and suffix:
// a value of the environment is bytes, so it holds bytes that are not UTF-8.
func SetNotUTF8Variable(t *testing.T, name, prefix string, invalid []int, suffix string) {
	t.Helper()
	value := []byte(prefix)
	for _, b := range invalid {
		value = append(value, byte(b))
	}
	t.Setenv(name, string(append(value, suffix...)))
}

// ClosedFileError is EBADF, the error of a call on a closed file.
func ClosedFileError() error { return syscall.EBADF }
