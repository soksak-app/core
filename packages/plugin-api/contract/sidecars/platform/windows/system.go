//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"unsafe"

	"soksak.local/sidecar-fixture/platform"
)

type system struct{}

func init() { platform.Register(system{}) }

// MaxExitCode is the largest exit code: Windows keeps a code of 32 bits, such as the status of an exception that ended a process.
func (system) MaxExitCode() int { return 0xFFFFFFFF }

// IgnoreTerm ignores the terminate signal of a host, which Windows delivers as a console break event, and the console interrupt.
// The Go runtime handles a console event only for a signal that a channel takes, so a channel takes them and nothing reads them
// after the first: signal.Ignore would leave the event to the default handler, which ends the process.
func (system) IgnoreTerm() {
	signal.Notify(make(chan os.Signal, 1), os.Interrupt, syscall.SIGTERM)
}

// SignalSelf ends the program with the exit code 1, with which a host force-kills a process on Windows, which has no signals; the
// terminate signal TERM while ignore-term holds is ignored.
func (system) SignalSelf(name string, ignoringTerm bool) error {
	if name == "" {
		return errors.New("no signal name")
	}
	if (name == "TERM" || name == "SIGTERM") && ignoringTerm {
		return nil
	}
	os.Exit(1)
	return nil
}

// DetachedAttributes ask for the start of a process outside the job of the group of the program. The job of a host group does
// not allow it, so the start fails there and detached fails, as a process of a group cannot leave its job on Windows.
func (system) DetachedAttributes() *syscall.SysProcAttr {
	const createBreakawayFromJob = 0x01000000
	return &syscall.SysProcAttr{CreationFlags: createBreakawayFromJob | syscall.CREATE_NEW_PROCESS_GROUP}
}

// errorPipeBusy is ERROR_PIPE_BUSY, the answer to the open of a named pipe whose instances are all connected.
const errorPipeBusy syscall.Errno = 231

// waitNamedPipe is WaitNamedPipeW of kernel32.
var waitNamedPipe = syscall.NewLazyDLL("kernel32.dll").NewProc("WaitNamedPipeW")

// OpenPath opens the file path with flag. A named pipe whose instances are all connected answers ERROR_PIPE_BUSY: the open waits
// with WaitNamedPipe until the server listens on an instance again and then opens it, as a FIFO opens once its other end does.
func (system) OpenPath(path string, flag int) (*os.File, error) {
	const waitForever = 0xffffffff
	// A pipe has no end of a file to append at, and refuses the append access: its writer appends by writing.
	if strings.HasPrefix(path, `\\.\pipe\`) {
		flag &^= os.O_APPEND
	}
	for {
		file, err := os.OpenFile(path, flag, 0o644)
		if !errors.Is(err, errorPipeBusy) {
			return file, err
		}
		name, err := syscall.UTF16PtrFromString(path)
		if err != nil {
			return nil, err
		}
		if done, _, err := waitNamedPipe.Call(uintptr(unsafe.Pointer(name)), waitForever); done == 0 {
			return nil, fmt.Errorf("%s: WaitNamedPipe: %w", path, err)
		}
	}
}
