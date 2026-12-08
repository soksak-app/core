// Package platform gives the checks of sok the file lock and the interrupt of their operating system. Windows sends a console
// control event to a process group, which the Go runtime delivers as SIGINT.
package platform

import (
	"errors"
	"fmt"
	"math"
	"os"
	"os/exec"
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

// PrepareInterrupt makes command the leader of a new process group, the group to which Interrupt sends its event. A Ctrl+Break
// event to the group of the test would end the test itself.
func PrepareInterrupt(command *exec.Cmd) {
	if command.SysProcAttr == nil {
		command.SysProcAttr = &syscall.SysProcAttr{}
	}
	command.SysProcAttr.CreationFlags |= sys.CREATE_NEW_PROCESS_GROUP
}

// Interrupt sends the interrupt of Windows to process, which PrepareInterrupt made the leader of its process group: a Ctrl+Break
// event of the console to that group, which the Go runtime of the process delivers as SIGINT.
func Interrupt(process *os.Process) error {
	if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(process.Pid)); err != nil {
		return fmt.Errorf("the Ctrl+Break event to the process group %d: %w", process.Pid, err)
	}
	return nil
}

// ByteEnvironment is the reason that a test sets no value of the environment that is not UTF-8: Windows keeps the environment as
// UTF-16 text, which holds no such value.
func ByteEnvironment() error {
	return errors.New("windows keeps the environment as utf-16 text, which holds no value that is not utf-8")
}

// ProcessReplacement is the reason that a test hands no command to another sok: the replacement of a process is not implemented on
// windows (docs/spec/cli.md#operating-systems).
func ProcessReplacement() error {
	return errors.New("process replacement is not implemented on windows")
}

// ClosedFileError is ERROR_INVALID_HANDLE, the error of a call on a closed file.
func ClosedFileError() error { return sys.ERROR_INVALID_HANDLE }
