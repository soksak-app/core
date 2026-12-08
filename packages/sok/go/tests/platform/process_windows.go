// Package platform gives the checks of sok the file lock and the interrupt of their operating system. Windows sends a console
// control event to a process group, which the Go runtime delivers as SIGINT.
package platform

import (
	"fmt"
	"math"
	"os"
	"os/exec"
	"syscall"
	"testing"
	"unicode/utf16"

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

// SetNotUTF8Variable sets the variable name of the environment of the test until it ends to prefix, the units invalid and suffix:
// Windows keeps the environment as UTF-16 units, so a value that is not UTF-8 text holds an unpaired surrogate, which
// SetEnvironmentVariableW keeps (docs/spec/agent-conversation.md#refusals).
func SetNotUTF8Variable(t *testing.T, name, prefix string, invalid []int, suffix string) {
	t.Helper()
	// t.Setenv restores the earlier value when the test ends.
	t.Setenv(name, "")
	value := utf16.Encode([]rune(prefix))
	for _, unit := range invalid {
		value = append(value, uint16(unit))
	}
	value = append(append(value, utf16.Encode([]rune(suffix))...), 0)
	key, err := sys.UTF16PtrFromString(name)
	if err != nil {
		t.Fatal(err)
	}
	if err := sys.SetEnvironmentVariable(key, &value[0]); err != nil {
		t.Fatalf("SetEnvironmentVariable %s: %v", name, err)
	}
}

// ClosedFileError is ERROR_INVALID_HANDLE, the error of a call on a closed file.
func ClosedFileError() error { return sys.ERROR_INVALID_HANDLE }
