//go:build windows

package windows

import (
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

const dispatchKeyEventMethod = "Input.dispatchKeyEvent"

// focusOfThread is the window that holds the keyboard focus of the thread of the test.
func focusOfThread() uintptr {
	focus, _, _ := procGetFocus.Call()
	return focus
}

// keyboardTestWebview registers a web view of window whose input queue sends its calls to a fake protocol, and returns the protocol.
// It is no main web view, so the workbench of the window is the window itself.
func keyboardTestWebview(t *testing.T, window uintptr) *mockProtocol {
	t.Helper()
	queue, protocol := newMockQueue()
	webviewsMu.Lock()
	webviews[window] = &nativeWebview{window: window, queue: *queue}
	webviewsMu.Unlock()
	t.Cleanup(func() {
		webviewsMu.Lock()
		delete(webviews, window)
		webviewsMu.Unlock()
	})
	return protocol
}

// injectKey injects the key a into window and fails the test unless it is answered as delivered.
func injectKey(t *testing.T, window uintptr) {
	t.Helper()
	result, reason, err := (implementation{}).InjectKey(platform.Window(window), "a", "", 0, true)
	if err != nil || result != platform.PointerDelivered {
		t.Fatalf("the key was answered %v %q %v, want delivered", result, reason, err)
	}
}

// completeAll completes the calls of protocol in their order, each of which starts the next one.
func completeAll(protocol *mockProtocol) {
	for index := 0; index < len(protocol.completes); index++ {
		protocol.completes[index](nil)
	}
}

// waitForDecision opens the wait of the keys of window for the decision of the workbench, as the release of a press on the workbench
// of a window that holds a surface opens it.
func waitForDecision(t *testing.T, window uintptr) {
	t.Helper()
	keyboard, err := keyboardOf(window)
	if err != nil {
		t.Fatal(err)
	}
	keyboards.Lock()
	keyboard.decision = true
	keyboards.Unlock()
}

// contract: platform.windows.keyboard.window-without-main-web-view-takes-the-keyboard
func TestTheKeyboardMovesToAWindowWithoutAMainWebView(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	child := editChild(t, window)
	procSetFocus.Call(child)
	if focus := focusOfThread(); focus != child {
		t.Fatalf("the edit control does not hold the focus: %#x holds it", focus)
	}
	(implementation{}).FocusWorkbench(platform.Window(window))
	if focus := focusOfThread(); focus != window {
		t.Fatalf("the focus is %#x after the move to the workbench, want the window %#x", focus, window)
	}
}

// contract: platform.windows.keyboard.modal-wait-keeps-the-keyboard
func TestAModalWaitKeepsTheKeyboardUntilItEnds(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	child := editChild(t, window)
	procSetFocus.Call(child)
	(implementation{}).ModalHold(platform.Window(window))
	(implementation{}).FocusWorkbench(platform.Window(window))
	if focus := focusOfThread(); focus != child {
		t.Fatalf("the focus is %#x while the modal waits, want the edit control %#x", focus, child)
	}
	(implementation{}).ModalHoldEnd(platform.Window(window))
	if focus := focusOfThread(); focus != window {
		t.Fatalf("the focus is %#x after the modal wait, want the window %#x of the recorded move", focus, window)
	}
}

// contract: platform.windows.keyboard.modal-wait-keeps-the-keyboard
func TestTheEndOfAModalWaitWithoutAMoveLeavesTheKeyboard(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	child := editChild(t, window)
	procSetFocus.Call(child)
	(implementation{}).ModalHold(platform.Window(window))
	(implementation{}).ModalHoldEnd(platform.Window(window))
	if focus := focusOfThread(); focus != child {
		t.Fatalf("the focus is %#x after the modal wait, want the edit control %#x", focus, child)
	}
	// A second end changes nothing.
	(implementation{}).ModalHoldEnd(platform.Window(window))
}

// contract: platform.windows.keyboard.injected-keys-wait-in-order
func TestInjectedKeysWaitForTheModalInTheirOrder(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	protocol := keyboardTestWebview(t, window)
	(implementation{}).ModalHold(platform.Window(window))
	injectKey(t, window)
	injectKey(t, window)
	if len(protocol.calls) != 0 {
		t.Fatalf("calls %v while the modal waits, want none", protocol.methods())
	}
	(implementation{}).ModalHoldEnd(platform.Window(window))
	injectKey(t, window)
	completeAll(protocol)
	if want := []string{focusEmulation.method, dispatchKeyEventMethod, dispatchKeyEventMethod, dispatchKeyEventMethod}; !reflect.DeepEqual(protocol.methods(), want) {
		t.Fatalf("calls %v, want %v", protocol.methods(), want)
	}
}

// contract: platform.windows.keyboard.injected-keys-wait-in-order
func TestKeysWaitWhileTheDecisionOrTheModalWaits(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	protocol := keyboardTestWebview(t, window)
	waitForDecision(t, window)
	(implementation{}).ModalHold(platform.Window(window))
	injectKey(t, window)
	(implementation{}).ModalHoldEnd(platform.Window(window))
	if len(protocol.calls) != 0 {
		t.Fatalf("calls %v while the decision waits, want none", protocol.methods())
	}
	(implementation{}).KeysDecided(platform.Window(window))
	completeAll(protocol)
	if want := []string{focusEmulation.method, dispatchKeyEventMethod}; !reflect.DeepEqual(protocol.methods(), want) {
		t.Fatalf("calls %v, want %v", protocol.methods(), want)
	}
}

// contract: platform.windows.keyboard.decision-ends-by-decided-page-end-or-press
func TestTheDecisionEndsByTheDecidedCallTheEndOfThePageOrAPress(t *testing.T) {
	holdDesktop(t)
	for name, end := range map[string]func(*testing.T, uintptr){
		"decided":    func(_ *testing.T, window uintptr) { (implementation{}).KeysDecided(platform.Window(window)) },
		"page ended": func(_ *testing.T, window uintptr) { (implementation{}).KeysPageEnded(platform.Window(window)) },
		"press": func(t *testing.T, window uintptr) {
			err := (implementation{}).InjectPointer(platform.Window(window), "mouse", 10, 10, phasePress, 0, 0, 0, 1,
				func(platform.PointerResult, platform.ButtonHeld, uintptr) {})
			if err != nil {
				t.Fatal(err)
			}
		},
	} {
		t.Run(name, func(t *testing.T) {
			window := testWindow(t)
			protocol := keyboardTestWebview(t, window)
			waitForDecision(t, window)
			injectKey(t, window)
			if len(protocol.calls) != 0 {
				t.Fatalf("calls %v while the decision waits, want none", protocol.methods())
			}
			end(t, window)
			completeAll(protocol)
			want := []string{focusEmulation.method, dispatchKeyEventMethod}
			if name == "press" {
				// The keys that waited go before the press.
				want = append(want, "Input.dispatchMouseEvent")
			}
			if !reflect.DeepEqual(protocol.methods(), want) {
				t.Fatalf("calls %v, want %v", protocol.methods(), want)
			}
		})
	}
}

// contract: platform.windows.keyboard.decision-ends-by-decided-page-end-or-press
func TestAWindowWhoseKeysDoNotWaitChangesNothingAtTheEnds(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	protocol := keyboardTestWebview(t, window)
	(implementation{}).KeysDecided(platform.Window(window))
	(implementation{}).KeysPageEnded(platform.Window(window))
	(implementation{}).ModalHoldEnd(platform.Window(window))
	injectKey(t, window)
	completeAll(protocol)
	if want := []string{focusEmulation.method, dispatchKeyEventMethod}; !reflect.DeepEqual(protocol.methods(), want) {
		t.Fatalf("calls %v, want %v", protocol.methods(), want)
	}
}

// contract: platform.windows.keyboard.close-drops-the-keys
func TestTheCloseOfAWindowDropsItsWaitingKeys(t *testing.T) {
	holdDesktop(t)
	captureNativeRecords()
	window := testWindow(t)
	protocol := keyboardTestWebview(t, window)
	(implementation{}).ModalHold(platform.Window(window))
	injectKey(t, window)
	injectKey(t, window)
	from := recordCount()
	destroyTestWindow(t, window)
	waitRecord(t, from, "of the dropped keys", func(record nativeRecord) bool {
		return record.level == "warn" && record.event == "native.keyboard.wait_dropped" &&
			reflect.DeepEqual(record.fields, map[string]any{"count": 2, "reason": "closed"})
	})
	if len(protocol.calls) != 0 {
		t.Fatalf("calls %v after the close, want none", protocol.methods())
	}
	keyboards.Lock()
	_, kept := keyboards.of[window]
	keyboards.Unlock()
	if kept {
		t.Fatal("the closed window keeps its keyboard state")
	}
}

// contract: platform.windows.keyboard.window-without-main-web-view-takes-the-keyboard
func TestKeyboardCallsForNoWindowMoveNothing(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	destroyTestWindow(t, window)
	captureNativeRecords()
	from := recordCount()
	for _, call := range []func(platform.Window){
		(implementation{}).FocusWorkbench,
		(implementation{}).KeysDecided,
		(implementation{}).KeysPageEnded,
		(implementation{}).ModalHold,
		(implementation{}).ModalHoldEnd,
	} {
		call(platform.Window(window))
	}
	keyboards.Lock()
	_, kept := keyboards.of[window]
	keyboards.Unlock()
	if kept {
		t.Fatal("a window that is gone has a keyboard state")
	}
	// A call for a window that is gone has no result, so its failure is a record of the native layer of Windows.
	nativeRecords.Lock()
	var failures []string
	for _, record := range nativeRecords.all[from:] {
		if record.fields["where"] == "workbench keyboard" || record.fields["where"] == "modal keyboard" {
			failures = append(failures, record.event)
		}
	}
	nativeRecords.Unlock()
	if len(failures) == 0 {
		t.Fatal("the keyboard calls for a window that is gone recorded no failure")
	}
	for _, event := range failures {
		if event != "native.record.error" {
			t.Fatalf("the keyboard calls for a window that is gone recorded %v", failures)
		}
	}
}

// contract: platform.windows.keyboard.surface-takes-the-keyboard-of-its-workbench
func TestTheKeyboardOfASurfaceHostGoesToTheWorkbenchOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	surface := windowPointer(testSurface(t, window))
	child := editChild(t, uintptr(window))
	procSetFocus.Call(child)
	(implementation{}).ModalHold(window)
	(implementation{}).FocusSurface(surface)
	if focus := focusOfThread(); focus != child {
		t.Fatalf("the focus is %#x while the modal waits, want the edit control %#x", focus, child)
	}
	(implementation{}).ModalHoldEnd(window)
	if focus := focusOfThread(); focus != uintptr(window) {
		t.Fatalf("the focus is %#x after the modal wait, want the window %#x of the surface", focus, uintptr(window))
	}
	procSetFocus.Call(child)
	(implementation{}).FocusSurface(surface)
	if focus := focusOfThread(); focus != uintptr(window) {
		t.Fatalf("the focus is %#x after the move to the surface, want the window %#x of the surface", focus, uintptr(window))
	}
	procSetFocus.Call(child)
	(implementation{}).CloseSurface(surface)
	(implementation{}).FocusSurface(surface)
	if focus := focusOfThread(); focus != child {
		t.Fatalf("the move to a closed surface host gave the focus to %#x, want it to stay with the edit control %#x", focus, child)
	}
}

// contract: platform.windows.keyboard.key-wait-state-reads-each-wait
func TestKeysWaitStateReadsEachWait(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	read := func(want [3]bool) {
		t.Helper()
		waiting, decision, modal, err := KeysWaitState(platform.Window(window))
		if err != nil {
			t.Fatal(err)
		}
		if got := [3]bool{waiting, decision, modal}; got != want {
			t.Fatalf("the key wait is waiting, decision, modal %v, want %v", got, want)
		}
	}
	read([3]bool{false, false, false})
	(implementation{}).ModalHold(platform.Window(window))
	read([3]bool{true, false, true})
	waitForDecision(t, window)
	read([3]bool{true, true, true})
	(implementation{}).ModalHoldEnd(platform.Window(window))
	read([3]bool{true, true, false})
	(implementation{}).KeysDecided(platform.Window(window))
	read([3]bool{false, false, false})
	destroyTestWindow(t, window)
	if _, _, _, err := KeysWaitState(platform.Window(window)); err == nil {
		t.Fatal("the key wait of a window that is gone was read")
	}
}
