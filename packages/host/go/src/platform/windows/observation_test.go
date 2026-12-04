//go:build windows

package windows

import (
	"strings"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procPeekMessageW              = user32.NewProc("PeekMessageW")
	procTranslateMessage          = user32.NewProc("TranslateMessage")
	procMsgWaitForMultipleObjects = user32.NewProc("MsgWaitForMultipleObjects")
)

const (
	pmRemove       = 0x0001
	qsAllInput     = 0x04FF
	wsVisibleChild = 0x50000000 // WS_CHILD | WS_VISIBLE
)

// runMessagesUntil runs the messages of the thread of the test until ended holds or the test waited five seconds, and tells whether
// ended holds.
func runMessagesUntil(ended func() bool) bool {
	const wait = 5 * time.Second
	start := time.Now()
	for !ended() && time.Since(start) < wait {
		rest := wait - time.Since(start)
		// The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
		procMsgWaitForMultipleObjects.Call(0, 0, 0, uintptr(rest.Milliseconds()), qsAllInput)
		var message [48]byte // MSG
		for {
			if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
				break
			}
			procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
			procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
		}
	}
	return ended()
}

// editChild is a child edit control of window, which takes the keyboard focus.
func editChild(t *testing.T, window uintptr) uintptr {
	t.Helper()
	class, _ := sys.UTF16PtrFromString("EDIT")
	child, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, wsVisibleChild, 0, 0, 100, 20, window, 0, 0, 0)
	if child == 0 {
		t.Fatalf("the test edit control was not created: %v", err)
	}
	return child
}

// observationAt returns the observation at address.
func observationAt(address unsafe.Pointer) *observation {
	observations.Lock()
	defer observations.Unlock()
	return observations.of[address]
}

// contract: platform.windows.observation.responder-follows-the-focus-inside-the-window
func TestTheResponderObservationReportsAFocusInsideItsWindow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	child := editChild(t, window)
	other := testWindow(t)
	count := 0
	first, err := (implementation{}).ObserveResponder(platform.Window(window), func() { count++ })
	if err != nil {
		t.Fatal(err)
	}
	hook := observationAt(first).hook
	focusChanged(hook, other)
	if count != 0 {
		t.Fatal("a focus outside the window is a change")
	}
	focusChanged(hook, child)
	if count != 1 {
		t.Fatalf("%d changes, want 1", count)
	}
	// A later observation of the window takes the changes; the earlier one calls back no more.
	later := 0
	second, err := (implementation{}).ObserveResponder(platform.Window(window), func() { later++ })
	if err != nil {
		t.Fatal(err)
	}
	focusChanged(hook, child)
	focusChanged(observationAt(second).hook, child)
	if count != 1 || later != 1 {
		t.Fatalf("changes %d and %d, want 1 and 1", count, later)
	}
	(implementation{}).EndResponderObservation(first)
	(implementation{}).EndResponderObservation(second)
	if observationAt(first) != nil || observationAt(second) != nil {
		t.Fatal("an ended observation remains")
	}
}

// contract: platform.windows.observation.responder-follows-the-focus-inside-the-window
func TestTheFocusOfAControlOfTheWindowIsDelivered(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	child := editChild(t, window)
	count := 0
	observation, err := (implementation{}).ObserveResponder(platform.Window(window), func() { count++ })
	if err != nil {
		t.Fatal(err)
	}
	defer (implementation{}).EndResponderObservation(observation)
	// The focus of a window of the thread changes while the thread holds no foreground, and the system reports the change.
	procSetFocus.Call(child)
	if !runMessagesUntil(func() bool { return count > 0 }) {
		t.Fatal("the change of the focus was not delivered")
	}
}

// contract: platform.windows.observation.cursor-and-sheet-never-change
func TestTheCursorAndTheSheetObservationsNeverChange(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	called := false
	cursor, err := (implementation{}).ObserveCursor(platform.Window(window), func() { called = true })
	if err != nil {
		t.Fatal(err)
	}
	sheet, err := (implementation{}).ObserveSheet(platform.Window(window), func() { called = true })
	if err != nil {
		t.Fatal(err)
	}
	if observationAt(cursor).hook != 0 || observationAt(sheet).hook != 0 || called {
		t.Fatal("a cursor or a sheet observation watches changes")
	}
	(implementation{}).EndCursorObservation(cursor)
	(implementation{}).EndSheetObservation(sheet)
	destroyTestWindow(t, window)
	if _, err := (implementation{}).ObserveSheet(platform.Window(window), func() {}); err == nil || !strings.Contains(err.Error(), "the window is gone") {
		t.Fatalf("error %v, want that the window is gone", err)
	}
}

// contract: platform.windows.layout.observer-without-transactions
func TestTheLayoutEndsAreWatchedWithoutTransactions(t *testing.T) {
	holdDesktop(t)
	if err := (implementation{}).WatchLayoutEnds(func(platform.Window) { t.Error("a layout transaction ended on Windows") }); err != nil {
		t.Fatal(err)
	}
}
