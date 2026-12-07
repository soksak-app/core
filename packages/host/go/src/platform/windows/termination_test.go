//go:build windows

package windows

import (
	"errors"
	"os"
	"reflect"
	"runtime"
	"syscall"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// quitRecord records the calls of a quit request state.
type quitRecord struct {
	calls []string
}

func (r *quitRecord) state() *quitRequestState {
	return &quitRequestState{
		quit:    func() { r.calls = append(r.calls, "quit") },
		block:   func() error { r.calls = append(r.calls, "block"); return nil },
		unblock: func() error { r.calls = append(r.calls, "unblock"); return nil },
		exit:    func(code int) { r.calls = append(r.calls, map[int]string{0: "exit 0", 1: "exit 1"}[code]) },
	}
}

// contract: platform.windows.quit-request.query-holds-the-session-until-the-answer
func TestTheQueryOfTheSessionEndHoldsItUntilTheAnswer(t *testing.T) {
	var record quitRecord
	state := record.state()
	if answer := state.query(); answer != 0 {
		t.Fatalf("the first query answered %d, want 0", answer)
	}
	if answer := state.query(); answer != 0 {
		t.Fatalf("a query while the save runs answered %d, want 0", answer)
	}
	state.answer()
	if answer := state.query(); answer != 1 {
		t.Fatalf("a query after the answer answered %d, want 1", answer)
	}
	state.end(true)
	if want := []string{"block", "quit", "unblock", "exit 0"}; !reflect.DeepEqual(record.calls, want) {
		t.Fatalf("calls %v, want %v", record.calls, want)
	}
}

// contract: platform.windows.quit-request.cancel-releases-the-session
func TestTheCancelOfTheQuitReleasesTheSession(t *testing.T) {
	var record quitRecord
	state := record.state()
	state.cancel()
	state.query()
	state.end(false)
	state.cancel()
	state.cancel()
	state.query()
	if want := []string{"block", "quit", "unblock", "block", "quit"}; !reflect.DeepEqual(record.calls, want) {
		t.Fatalf("calls %v, want %v", record.calls, want)
	}
}

// contract: platform.windows.quit-request.session-end-ends-the-process
func TestTheEndOfTheSessionBeforeTheAnswerEndsTheProcessWithAFailure(t *testing.T) {
	var record quitRecord
	state := record.state()
	state.block = func() error { return errors.New("refused") }
	state.query()
	state.end(true)
	if want := []string{"quit", "exit 1"}; !reflect.DeepEqual(record.calls, want) {
		t.Fatalf("calls %v, want %v", record.calls, want)
	}
}

var procSendMessageW = user32.NewProc("SendMessageW")
var procShutdownBlockReasonQuery = user32.NewProc("ShutdownBlockReasonQuery")
var procGetDesktopWindow = user32.NewProc("GetDesktopWindow")

// contract: platform.windows.quit-request.query-holds-the-session-until-the-answer
func TestTheQuitRequestWindowReceivesTheQueryOfTheSessionEnd(t *testing.T) {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	quits := make(chan [2]any, 1)
	if err := (implementation{}).OnQuitRequest(func(pid int, sender string) { quits <- [2]any{pid, sender} }); err != nil {
		t.Fatal(err)
	}
	window := quitRequests.window
	const gaParent = 1
	parent, _, _ := procGetAncestor.Call(window, gaParent)
	desktop, _, _ := procGetDesktopWindow.Call()
	if parent != desktop {
		t.Fatalf("the parent of the window is %#x, not the desktop %#x, so the window receives no broadcast", parent, desktop)
	}
	// The window belongs to this thread, so SendMessageW calls its procedure at once.
	if answer, _, _ := procSendMessageW.Call(window, wmQueryEndSession, 0, 0); answer != 0 {
		t.Fatalf("the query answered %d, want 0", answer)
	}
	if quit := <-quits; quit != [2]any{0, ""} {
		t.Fatalf("quit %v", quit)
	}
	reason := make([]uint16, 256)
	length := uint32(len(reason))
	if held, _, err := procShutdownBlockReasonQuery.Call(window, uintptr(unsafe.Pointer(&reason[0])), uintptr(unsafe.Pointer(&length))); held == 0 {
		t.Fatalf("no reason holds the session end: %v", err)
	}
	(implementation{}).AnswerQuitRequests()
	length = uint32(len(reason))
	if held, _, _ := procShutdownBlockReasonQuery.Call(window, uintptr(unsafe.Pointer(&reason[0])), uintptr(unsafe.Pointer(&length))); held != 0 {
		t.Fatal("the reason holds the session end after the answer")
	}
	if answer, _, _ := procSendMessageW.Call(window, wmQueryEndSession, 0, 0); answer != 1 {
		t.Fatalf("the query after the answer answered %d, want 1", answer)
	}
	if err := (implementation{}).OnQuitRequest(func(int, string) {}); err == nil || err.Error() != "the quit request handler is already registered" {
		t.Fatalf("second registration: %v", err)
	}
}

// contract: platform.windows.signals.async-guard-requires-the-main-thread
func TestTheAsyncSignalGuardRefusesAnotherThread(t *testing.T) {
	// A test goroutine may run on the main thread of the process, which no goroutine locks in a test. While one goroutine holds the
	// main thread locked, another locked goroutine runs on another thread.
	var call func() error
	call = func() error {
		done := make(chan error, 1)
		go func() {
			runtime.LockOSThread()
			defer runtime.UnlockOSThread()
			if sys.GetCurrentThreadId() == mainThread {
				done <- call()
				return
			}
			done <- implementation{}.BlockAsyncSignals()
		}()
		return <-done
	}
	err := call()
	want := "block asynchronous signals: the calling thread is not the main thread"
	if err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}

// contract: platform.windows.signals.async-guard-requires-the-main-thread
func TestTheAsyncSignalGuardAcceptsTheMainThread(t *testing.T) {
	if err := asyncSignalGuard(7, 7); err != nil {
		t.Fatalf("the guard on the main thread failed: %v", err)
	}
	if err := asyncSignalGuard(9, 7); err == nil {
		t.Fatal("the guard on thread 9 passed, and the main thread is 7")
	}
}

// The Go runtime delivers a Ctrl+C and a Ctrl+Break as os.Interrupt and the close of the console, a logoff and a shutdown as
// SIGTERM, so the handler takes those two signals. The first event runs the quit with its signal and no sender after the handler
// hands the next events to the default handler, and an event after it stays for the default handler.
// contract: platform.windows.termination.first-console-event-requests-the-quit
func TestTheFirstConsoleEventRequestsTheQuitAndTheNextPassOn(t *testing.T) {
	if want := []os.Signal{os.Interrupt, syscall.SIGTERM}; !reflect.DeepEqual(terminationSignals, want) {
		t.Fatalf("termination signals = %v, want %v", terminationSignals, want)
	}
	for _, event := range []os.Signal{os.Interrupt, syscall.SIGTERM} {
		received := make(chan os.Signal, 2)
		received <- event
		received <- event
		var calls []string
		quitOnFirst(received, func() { calls = append(calls, "pass") }, func(value os.Signal, sender int) {
			calls = append(calls, "quit")
			if value != event || sender != 0 {
				t.Errorf("quit(%v, %d), want quit(%v, 0)", value, sender, event)
			}
		})
		if want := []string{"pass", "quit"}; !reflect.DeepEqual(calls, want) {
			t.Errorf("calls of %v = %v, want %v", event, calls, want)
		}
		if len(received) != 1 {
			t.Errorf("events left for the default handler after %v = %d, want 1", event, len(received))
		}
	}
}
