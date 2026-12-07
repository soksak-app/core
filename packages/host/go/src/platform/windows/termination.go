//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"os/signal"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// BlockAsyncSignals guards the main thread against the handlers of asynchronous events, which Windows needs no mask for: the system
// delivers no asynchronous signal to a thread. A fault is a structured exception that the faulting thread handles, synchronously, as
// SIGSEGV is on Linux; the system runs a console control handler, the termination events of OnTermination, on a new thread of the
// process; and the Go runtime preempts and profiles a thread by suspending it from another thread (SuspendThread and
// GetThreadContext), and injects its preemption only into a thread that runs Go code at a safe point, so no Go code runs on a main
// thread that runs the code of the system. The guard therefore holds on the main thread without a change, and the operation fails
// on another thread, as the operation of Linux and macOS does (docs/spec/hosts.md, main thread of the Wails host).
func (implementation) BlockAsyncSignals() error {
	return asyncSignalGuard(sys.GetCurrentThreadId(), mainThread)
}

// asyncSignalGuard is the guard of the main thread against asynchronous signals when current is the calling thread and main the
// main thread of the process.
func asyncSignalGuard(current, main uint32) error {
	if current != main {
		return errors.New("block asynchronous signals: the calling thread is not the main thread")
	}
	return nil
}

// terminationSignals are the console control events that the Go runtime delivers as signals on Windows: a Ctrl+C or a Ctrl+Break as
// os.Interrupt, and the close of the console, a logoff and a shutdown as SIGTERM.
var terminationSignals = []os.Signal{os.Interrupt, syscall.SIGTERM}

// OnTermination calls quit with the first console control event that ends the process. Windows names no sender of a console control
// event, so the sender is 0. The handler is removed before quit runs, so the next event ends the process with the default handler.
func (implementation) OnTermination(quit func(signal os.Signal, senderPid int)) error {
	received := make(chan os.Signal, 1)
	signal.Notify(received, terminationSignals...)
	routine.Go("termination-signal", func() {
		quitOnFirst(received, func() { signal.Reset(terminationSignals...) }, quit)
	})
	return nil
}

// quitOnFirst waits for the first termination event of received, hands each event after it to the default handler with pass, and
// then calls quit with the event and no sender.
func quitOnFirst(received <-chan os.Signal, pass func(), quit func(signal os.Signal, senderPid int)) {
	value := <-received
	pass()
	quit(value, 0)
}

// The quit request of the session on Windows: a logoff or a shutdown asks each top-level window with WM_QUERYENDSESSION whether
// the session may end, and tells it with WM_ENDSESSION whether it ends. A message-only window receives no such broadcast, so the
// host creates a hidden top-level window on the UI thread for them. The first query calls quit, holds the end of the session with
// a reason that the system shows (ShutdownBlockReasonCreate) and answers that the session may not end yet; the system waits for
// the application while the reason holds. AnswerQuitRequests removes the reason after the save, so the system continues when
// the process ended, and CancelQuitRequests removes it when a window keeps a modified tab. A WM_ENDSESSION that ends the session
// ends the process.

var (
	procShutdownBlockReasonCreate  = user32.NewProc("ShutdownBlockReasonCreate")
	procShutdownBlockReasonDestroy = user32.NewProc("ShutdownBlockReasonDestroy")
)

const (
	wmQueryEndSession = 0x0011
	wmEndSession      = 0x0016
)

// quitReason is the reason that the system shows while the host holds the end of the session.
const quitReason = "The application saves its open windows."

// quitRequestState is the quit request of the session that the window received. The UI thread owns it.
type quitRequestState struct {
	// quit starts the quit of the host, block holds the end of the session, unblock releases it, and exit ends the process.
	quit    func()
	block   func() error
	unblock func() error
	exit    func(code int)
	// pending is a query whose answer the host has not given, and answered tells that the save after a query ended.
	pending, answered bool
}

// query answers WM_QUERYENDSESSION: 1 lets the session end, 0 holds it. The first query of a quit starts the quit.
func (s *quitRequestState) query() uintptr {
	if s.answered {
		return 1
	}
	if !s.pending {
		s.pending = true
		if err := s.block(); err != nil {
			fmt.Fprintf(os.Stderr, "quit request: %v\n", err)
		}
		s.quit()
	}
	return 0
}

// release removes the reason of a pending query and tells whether one was pending.
func (s *quitRequestState) release() bool {
	if !s.pending {
		return false
	}
	s.pending = false
	if err := s.unblock(); err != nil {
		fmt.Fprintf(os.Stderr, "quit request: %v\n", err)
	}
	return true
}

// answer lets the session end after the save.
func (s *quitRequestState) answer() {
	if s.release() {
		s.answered = true
	}
}

// cancel lets the session continue with the application.
func (s *quitRequestState) cancel() {
	s.release()
}

// end handles WM_ENDSESSION: a session that ends ends the process, with status 1 when the save had not ended.
func (s *quitRequestState) end(ending bool) {
	if !ending {
		return
	}
	if s.answered {
		s.exit(0)
		return
	}
	fmt.Fprintln(os.Stderr, "quit request: the session ended before the save of the windows ended")
	s.exit(1)
}

// quitRequests is the window of the quit requests and its state. The UI thread owns them.
var quitRequests struct {
	window uintptr
	state  *quitRequestState
}

// OnQuitRequest creates the window of the quit requests of the session. quit receives no sender, because Windows names none.
// Call it on the UI thread.
func (implementation) OnQuitRequest(quit func(senderPid int, sender string)) error {
	if quitRequests.window != 0 {
		return errors.New("the quit request handler is already registered")
	}
	state := &quitRequestState{
		quit: func() { routine.Go("quit-request", func() { quit(0, "") }) },
		exit: os.Exit,
	}
	window, err := createWindow("soksak-quit-request", syscall.NewCallback(func(window, message, wParam, lParam uintptr) uintptr {
		switch message {
		case wmQueryEndSession:
			return state.query()
		case wmEndSession:
			state.end(wParam != 0)
			return 0
		}
		// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
		result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
		return result
	}), 0, 0)
	if err != nil {
		return fmt.Errorf("failed to register the quit request handler: %w", err)
	}
	reason, err := sys.UTF16PtrFromString(quitReason)
	if err != nil {
		return err
	}
	state.block = func() error {
		if held, _, err := procShutdownBlockReasonCreate.Call(window, uintptr(unsafe.Pointer(reason))); held == 0 {
			return fmt.Errorf("ShutdownBlockReasonCreate: %w", err)
		}
		return nil
	}
	state.unblock = func() error {
		if released, _, err := procShutdownBlockReasonDestroy.Call(window); released == 0 {
			return fmt.Errorf("ShutdownBlockReasonDestroy: %w", err)
		}
		return nil
	}
	quitRequests.window, quitRequests.state = window, state
	return nil
}

// QuitEventType is -1: Windows names no event of the menu or of a key that asked for a quit.
func (implementation) QuitEventType() int { return -1 }

// AnswerQuitRequests lets the session end after the save. Call it on the UI thread.
func (implementation) AnswerQuitRequests() {
	if quitRequests.state != nil {
		quitRequests.state.answer()
	}
}

// CancelQuitRequests lets the session continue with the application. Call it on the UI thread.
func (implementation) CancelQuitRequests() {
	if quitRequests.state != nil {
		quitRequests.state.cancel()
	}
}
