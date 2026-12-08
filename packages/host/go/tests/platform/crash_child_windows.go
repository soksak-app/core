//go:build windows

package platform

import (
	"encoding/binary"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"runtime"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// CrashChild is a child that a test starts to crash on purpose.
type CrashChild struct {
	command *exec.Cmd
	ended   chan debugResult
}

// debugResult is the end of the debug loop of a crash child: the number of crashes that the test answered, or the error of the loop.
type debugResult struct {
	handled int
	err     error
}

var (
	debugAPI           = sys.NewLazySystemDLL("kernel32.dll")
	waitForDebugEvent  = debugAPI.NewProc("WaitForDebugEvent")
	continueDebugEvent = debugAPI.NewProc("ContinueDebugEvent")
)

// The values of the debug API (minwinbase.h, winnt.h).
const (
	debugOnlyThisProcess    = 0x00000002
	exceptionDebugEvent     = 1
	createProcessDebugEvent = 3
	exitProcessDebugEvent   = 5
	loadDllDebugEvent       = 6
	dbgContinue             = 0x00010002
	dbgExceptionNotHandled  = 0x80010001
	exceptionBreakpoint     = 0x80000003
	// The offset of dwFirstChance in EXCEPTION_DEBUG_INFO: it follows the EXCEPTION_RECORD of a 64-bit system.
	firstChanceOffset = 152
)

// debugEvent is DEBUG_EVENT of a 64-bit system: the code, the process and the thread of the event, and the union of its information
// at offset 16.
type debugEvent struct {
	code      uint32
	processID uint32
	threadID  uint32
	_         uint32
	info      [160]byte
}

// SpawnCrashChild starts executable with arguments and the NAME=VALUE entry environment added to the inherited environment; its
// standard output and standard error go to output. The test starts the child as its debugger, so the fail-fast exception by which a
// crash of the child ends it reaches the test instead of Windows Error Reporting: the test answers it by ending the child with the
// code of the exception, so the system keeps no report of the crash. The debug API binds the debugger to the thread that started
// the child, so one locked thread starts the child and runs its debug loop.
func SpawnCrashChild(executable string, arguments []string, environment string, output *os.File) (*CrashChild, error) {
	command := exec.Command(executable, arguments...)
	command.Env = append(os.Environ(), environment)
	command.Stdout = output
	command.Stderr = output
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: debugOnlyThisProcess}
	started := make(chan error, 1)
	ended := make(chan debugResult, 1)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		if err := command.Start(); err != nil {
			started <- fmt.Errorf("start the crash child %s: %w", executable, err)
			return
		}
		started <- nil
		handled, err := debugLoop()
		ended <- debugResult{handled: handled, err: err}
	}()
	if err := <-started; err != nil {
		return nil, err
	}
	return &CrashChild{command: command, ended: ended}, nil
}

// debugLoop answers the debug events of the child until it ends and returns the number of crashes that it answered. The first
// chance of an exception passes to the handlers of the child, as the Go runtime handles its own exceptions, and the breakpoint of
// the loader continues. An exception that no handler of the child takes, its last chance or a fail-fast exception, which bypasses
// every handler, is a crash: the loop ends the child with the code of the exception.
func debugLoop() (int, error) {
	handled := 0
	var process sys.Handle
	for {
		var event debugEvent
		if ok, _, err := waitForDebugEvent.Call(uintptr(unsafe.Pointer(&event)), uintptr(sys.INFINITE)); ok == 0 {
			return handled, fmt.Errorf("wait for a debug event of the crash child: %w", err)
		}
		status := uintptr(dbgContinue)
		switch event.code {
		case createProcessDebugEvent:
			// CREATE_PROCESS_DEBUG_INFO: the file of the image, which the debugger closes, and the process.
			closeHandle(event.info[0:8])
			process = sys.Handle(binary.LittleEndian.Uint64(event.info[8:16]))
		case loadDllDebugEvent:
			closeHandle(event.info[0:8])
		case exceptionDebugEvent:
			code := binary.LittleEndian.Uint32(event.info[0:4])
			firstChance := binary.LittleEndian.Uint32(event.info[firstChanceOffset:firstChanceOffset+4]) != 0
			switch {
			case firstChance && code == exceptionBreakpoint:
			case firstChance && !failFast(event.info[4:8]):
				status = dbgExceptionNotHandled
			default:
				handled++
				if err := sys.TerminateProcess(process, code); err != nil {
					return handled, fmt.Errorf("end the crash child: %w", err)
				}
			}
		}
		if ok, _, err := continueDebugEvent.Call(uintptr(event.processID), uintptr(event.threadID), status); ok == 0 {
			return handled, fmt.Errorf("continue the crash child: %w", err)
		}
		if event.code == exitProcessDebugEvent {
			return handled, nil
		}
	}
}

// failFast reports whether the flags of an exception record mark the fail-fast exception of RaiseFailFastException, which the
// system raises as not continuable.
func failFast(flags []byte) bool {
	const exceptionNoncontinuable = 0x1
	return binary.LittleEndian.Uint32(flags)&exceptionNoncontinuable != 0
}

// closeHandle closes the handle that the 8 bytes of field hold, when there is one.
func closeHandle(field []byte) {
	if handle := sys.Handle(binary.LittleEndian.Uint64(field)); handle != 0 {
		sys.CloseHandle(handle)
	}
}

// Wait waits for the child to end and returns its wait status and the number of crashes that the test answered.
func (child *CrashChild) Wait() (syscall.WaitStatus, int, error) {
	result := <-child.ended
	var exit *exec.ExitError
	if err := child.command.Wait(); err != nil && !errors.As(err, &exit) {
		return syscall.WaitStatus{}, result.handled, errors.Join(result.err, fmt.Errorf("wait for the crash child: %w", err))
	}
	status, ok := child.command.ProcessState.Sys().(syscall.WaitStatus)
	if !ok {
		return syscall.WaitStatus{}, result.handled, fmt.Errorf("the crash child has no wait status: %T", child.command.ProcessState.Sys())
	}
	return status, result.handled, result.err
}

// goFatalExitCode is the code of the fail-fast exception by which the Go runtime ends a process at a fatal error under the
// traceback mode crash, the exit status 2 of a failing Go program (dieFromException of the runtime).
const goFatalExitCode = 2

// EndedBySystemCrash reports whether status is the end of a Go process by the system crash of a fatal error: on Windows the
// fail-fast exception with the code 2, which is also the exit status of the process.
func EndedBySystemCrash(status syscall.WaitStatus) bool {
	return status.ExitCode == goFatalExitCode
}

// AbortSelf answers that the abort of the process by a signal is not implemented on this operating system.
func AbortSelf() error {
	return fmt.Errorf("abort of the process by a signal is not implemented on %s", runtime.GOOS)
}
