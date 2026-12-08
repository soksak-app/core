package platform

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"runtime"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	procWaitForDebugEvent      = kernel32.NewProc("WaitForDebugEvent")
	procContinueDebugEvent     = kernel32.NewProc("ContinueDebugEvent")
	procRaiseFailFastException = kernel32.NewProc("RaiseFailFastException")
)

// The debug events and answers of the Windows debugging API (minwinbase.h, winnt.h) that the crash child reads.
const (
	exceptionDebugEvent      = 1
	createProcessDebugEvent  = 3
	exitProcessDebugEvent    = 5
	loadDllDebugEvent        = 6
	debugContinue            = 0x00010002 // DBG_CONTINUE
	debugExceptionNotHandled = 0x80010001 // DBG_EXCEPTION_NOT_HANDLED
	exceptionBreakpoint      = 0x80000003 // STATUS_BREAKPOINT, which the loader raises once for an attached debugger
	exceptionWow64Breakpoint = 0x4000001F // STATUS_WX86_BREAKPOINT, the same for a 32-bit process
)

// debugEvent is DEBUG_EVENT: the code, the process and the thread of the event and the union of its information, whose largest
// member, EXCEPTION_DEBUG_INFO, takes 160 bytes at an offset of 16 bytes on a 64-bit system.
type debugEvent struct {
	code, process, thread uint32
	information           [20]uint64
}

// exception reads EXCEPTION_DEBUG_INFO: the code of the exception record and whether the event is its first chance.
func (event *debugEvent) exception() (code uint32, firstChance bool) {
	bytes := (*[160]byte)(unsafe.Pointer(&event.information))
	return *(*uint32)(unsafe.Pointer(&bytes[0])), *(*uint32)(unsafe.Pointer(&bytes[152])) != 0
}

// fileHandle reads hFile, the first member of CREATE_PROCESS_DEBUG_INFO and of LOAD_DLL_DEBUG_INFO, which the debugger closes.
func (event *debugEvent) fileHandle() sys.Handle { return sys.Handle(event.information[0]) }

// processHandle reads hProcess of CREATE_PROCESS_DEBUG_INFO, which the system closes when the debugging ends.
func (event *debugEvent) processHandle() sys.Handle { return sys.Handle(event.information[1]) }

// CrashChild is a child that a test starts to crash on purpose.
type CrashChild struct{ done chan crashEnd }

// crashEnd is the end of a crash child: its wait status, the number of crash exceptions that the test answered, and an error.
type crashEnd struct {
	status  syscall.WaitStatus
	handled int
	err     error
}

// SpawnCrashChild starts executable with arguments and the NAME=VALUE entry environment added to the inherited environment; its
// standard output and standard error go to output. The test is the debugger of the child (DEBUG_ONLY_THIS_PROCESS) and answers
// its crash exception, the fail-fast exception that the Go runtime raises under the traceback level crash or an exception that no
// handler of the child handled, by ending the child with the code of the exception, so Windows Error Reporting receives no crash
// of it. The system delivers the debug events only to the thread that started the child, so one locked goroutine starts the child
// and reads its events until it exits.
func SpawnCrashChild(executable string, arguments []string, environment string, output *os.File) (*CrashChild, error) {
	command := exec.Command(executable, arguments...)
	command.Env = append(os.Environ(), environment)
	command.Stdout = output
	command.Stderr = output
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: sys.DEBUG_ONLY_THIS_PROCESS}
	started := make(chan error, 1)
	child := &CrashChild{done: make(chan crashEnd, 1)}
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		if err := command.Start(); err != nil {
			started <- fmt.Errorf("start the crash child %s: %w", executable, err)
			return
		}
		started <- nil
		handled, err := debugUntilExit()
		wait := command.Wait()
		var exit *exec.ExitError
		if wait != nil && !errors.As(wait, &exit) {
			err = errors.Join(err, fmt.Errorf("wait for the crash child: %w", wait))
		}
		status, _ := command.ProcessState.Sys().(syscall.WaitStatus)
		child.done <- crashEnd{status: status, handled: handled, err: err}
	}()
	if err := <-started; err != nil {
		return nil, err
	}
	return child, nil
}

// debugUntilExit reads the debug events of the child until it exits and returns the number of crash exceptions that it answered.
// The first-chance exceptions go to the handlers of the child; a second chance, which no handler took, and the fail-fast
// exception, which the system raises past every handler, end the child with the code of the exception.
func debugUntilExit() (int, error) {
	handled := 0
	var process sys.Handle
	for {
		var event debugEvent
		if got, _, err := procWaitForDebugEvent.Call(uintptr(unsafe.Pointer(&event)), uintptr(sys.INFINITE)); got == 0 {
			return handled, fmt.Errorf("the debug event of the crash child: %w", err)
		}
		answer := uintptr(debugContinue)
		switch event.code {
		case createProcessDebugEvent:
			process = event.processHandle()
			if err := closeDebugFile(event.fileHandle()); err != nil {
				return handled, err
			}
		case loadDllDebugEvent:
			if err := closeDebugFile(event.fileHandle()); err != nil {
				return handled, err
			}
		case exceptionDebugEvent:
			code, firstChance := event.exception()
			switch {
			case code == exceptionBreakpoint || code == exceptionWow64Breakpoint:
			case firstChance && code != failFastCode:
				answer = debugExceptionNotHandled
			default:
				handled++
				if err := sys.TerminateProcess(process, code); err != nil {
					return handled, fmt.Errorf("end the crash child after its exception %#x: %w", code, err)
				}
			}
		}
		if ok, _, err := procContinueDebugEvent.Call(uintptr(event.process), uintptr(event.thread), answer); ok == 0 {
			return handled, fmt.Errorf("continue the crash child: %w", err)
		}
		if event.code == exitProcessDebugEvent {
			return handled, nil
		}
	}
}

// failFastCode is the code of the fail-fast exception that the Go runtime raises for a fatal error without a fault under the
// traceback level crash, the exit status 2 of a failing Go program (runtime.dieFromException).
const failFastCode = 2

// closeDebugFile closes the file handle of a debug event, which the debugger owns; an event without a file has the handle 0.
func closeDebugFile(file sys.Handle) error {
	if file == 0 {
		return nil
	}
	if err := sys.CloseHandle(file); err != nil {
		return fmt.Errorf("close the image file of a debug event of the crash child: %w", err)
	}
	return nil
}

// Wait waits for the child to end and returns its wait status and the number of crash exceptions that the test answered.
func (child *CrashChild) Wait() (syscall.WaitStatus, int, error) {
	end := <-child.done
	return end.status, end.handled, end.err
}

// AbortSelf ends the calling process by a fail-fast exception, as the Go runtime ends a process under the traceback level crash,
// so Windows Error Reporting receives the crash of the process. It returns only when the system refuses the exception.
func AbortSelf() error {
	_, _, err := procRaiseFailFastException.Call(0, 0, 0)
	return fmt.Errorf("RaiseFailFastException: %w", err)
}

// EndedByTheRuntimeCrash reports whether the wait status is the end of a runtime fatal error under the traceback level crash: the
// fail-fast exception of the Go runtime, whose code the crash child ends with.
func EndedByTheRuntimeCrash(status syscall.WaitStatus) bool {
	return status.ExitStatus() == failFastCode
}
