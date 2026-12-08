//go:build windows

package windows

// The keyboard of the workbench of a window on Windows (docs/spec/native-surfaces.md#keyboard-of-a-surface,
// docs/spec/native-modals.md#keyboard), with the key wait of the other systems (window_keyboard.c of the native library on Linux).
// The workbench of a window is its registered main web view, which takes the keyboard through ICoreWebView2Controller::MoveFocus,
// or, in a window without one, the window itself, which takes it through SetFocus. A surface host of Windows holds no view, no
// document region and no image region yet (F1798-90-8-5), so a move of the keyboard to a surface gives it to the workbench of the
// window of the surface, as for a surface module of the main page. A modal keeps the keyboard where it is: while the keys wait for a
// modal, or while the focus is in a native web view of the window (webview.go).
//
// The key wait of a window keeps the keys that InjectKey gives the window while the decision of the workbench or a modal waits, and
// gives them in their order to the input queue of the web view of the window when the last wait ends. No pointer input waits, and no
// time or count ends a wait. The keys of a person go from the system to the window that holds the focus, which for a WebView2 is a
// window of its browser process, and they do not wait yet (F1798-90-8-18). Call every function on the UI thread, which owns the
// windows.

import (
	"fmt"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var procSetFocus = user32.NewProc("SetFocus")

// keyboardSubclass is the identifier of the subclass procedure that drops the keyboard state of a window at its destruction.
const keyboardSubclass = 0x736f6b6b

// windowKeyboard is the keyboard state of one window: whether its keys wait for the decision of the workbench or for a modal, the
// keys that wait in their order, and whether a move of the keyboard was asked for, which the end of a modal runs. The state lives
// until the window is destroyed.
type windowKeyboard struct {
	decision, modal bool
	keys            []func()
	moved           bool
}

func (k *windowKeyboard) waiting() bool { return k.decision || k.modal }

// keyboards holds the keyboard state of each window that has one.
var keyboards = struct {
	sync.Mutex
	of map[uintptr]*windowKeyboard
}{of: map[uintptr]*windowKeyboard{}}

// reportKeyboard records the failure of a keyboard operation of where, which has no result.
func reportKeyboard(where string, err error) {
	logError(where, fmt.Sprint(err))
}

// keyboardOf returns the keyboard state of window, which the first call creates; the destruction of the window drops it.
func keyboardOf(window uintptr) (*windowKeyboard, error) {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	keyboards.Unlock()
	if keyboard != nil {
		return keyboard, nil
	}
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(window, keyboardDestroyed(), keyboardSubclass, 0); done == 0 {
		return nil, fmt.Errorf("the window %#x was not subclassed for its keyboard", window)
	}
	keyboard = &windowKeyboard{}
	keyboards.Lock()
	keyboards.of[window] = keyboard
	keyboards.Unlock()
	return keyboard, nil
}

// keyboardDestroyed is the subclass procedure of a window with a keyboard state: the destruction of the window drops its keys.
var keyboardDestroyed = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		if message == wmDestroy {
			dropKeys(window)
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, keyboardSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// dropKeys drops the keyboard state of a window that closes and records how many keys waited.
func dropKeys(window uintptr) {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	delete(keyboards.of, window)
	keyboards.Unlock()
	if keyboard != nil {
		recordDroppedKeys(len(keyboard.keys))
	}
}

// recordDroppedKeys records the keys that a window that closed dropped.
func recordDroppedKeys(count int) {
	if count == 0 {
		return
	}
	platform.RecordNative("warn", "native.keyboard.wait_dropped", map[string]any{"count": count, "reason": "closed"})
}

// keysWait tells whether the keys of window wait.
func keysWait(window uintptr) bool {
	keyboards.Lock()
	defer keyboards.Unlock()
	keyboard := keyboards.of[window]
	return keyboard != nil && keyboard.waiting()
}

// KeysWaitState reads the key wait of window: whether its keys wait, whether they wait for the decision of the workbench and whether
// they wait for a modal. A window without a keyboard state has no wait, and a handle that names no window is refused. The native test
// interface of the Go host tests reads it, as the tests of the other systems read the key wait from their native library
// (docs/spec/hosts.md#windows-state). Call it on the UI thread.
func KeysWaitState(window platform.Window) (waiting, decision, modal bool, err error) {
	if !windowExists(uintptr(window)) {
		return false, false, false, fmt.Errorf("the key wait names no window: %#x", uintptr(window))
	}
	keyboards.Lock()
	defer keyboards.Unlock()
	keyboard := keyboards.of[uintptr(window)]
	if keyboard == nil {
		return false, false, false, nil
	}
	return keyboard.waiting(), keyboard.decision, keyboard.modal, nil
}

// waitKey lets the key that deliver gives wait in the key wait of window, which keysWait found open.
func waitKey(window uintptr, deliver func()) {
	keyboards.Lock()
	defer keyboards.Unlock()
	if keyboard := keyboards.of[window]; keyboard != nil {
		keyboard.keys = append(keyboard.keys, deliver)
	}
}

// giveKeys ends the key wait of window: the keys that waited go in their order. A key whose delivery lets the keys of the window wait
// again waits again with the keys after it, ahead of the keys that came after them, and the destruction of the window during a
// delivery drops the keys after it.
func giveKeys(window uintptr) {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	if keyboard == nil {
		keyboards.Unlock()
		return
	}
	keyboard.decision, keyboard.modal = false, false
	keys := keyboard.keys
	keyboard.keys = nil
	keyboards.Unlock()
	for index, deliver := range keys {
		keyboards.Lock()
		now := keyboards.of[window]
		if now != nil && now.waiting() {
			now.keys = append(append([]func(){}, keys[index:]...), now.keys...)
		}
		keyboards.Unlock()
		if now == nil {
			recordDroppedKeys(len(keys) - index)
			return
		}
		if now.waiting() {
			return
		}
		deliver()
	}
}

// endDecision ends the wait for the decision of window; the keys go when no modal waits.
func endDecision(window uintptr) {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	give := false
	// silent: a window whose keys do not wait has no decision to end.
	if keyboard != nil && keyboard.waiting() {
		keyboard.decision = false
		give = !keyboard.modal
	}
	keyboards.Unlock()
	if give {
		giveKeys(window)
	}
}

// keysPressed ends the wait for the decision of window at a press of the window, so the keys that waited go before the press. A modal
// wait keeps the keys at a press.
func keysPressed(window uintptr) {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	deciding := keyboard != nil && keyboard.waiting() && keyboard.decision
	keyboards.Unlock()
	if deciding {
		endDecision(window)
	}
}

// focusWorkbenchNow gives the keyboard of window to its workbench: the main web view, or the window itself without one. A window that
// closed takes no keyboard, and the move then records no error (docs/spec/native-surfaces.md#keyboard-of-a-surface).
func focusWorkbenchNow(window uintptr) {
	if !windowExists(window) {
		return
	}
	// silent: a window without a main web view draws its workbench itself, and the window takes the keyboard below.
	if view, err := mainWebviewOf(platform.Window(window)); err == nil {
		if result := comCall(view.controller, controllerMoveFocus, 0); failedResult(result) { // COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC
			reportKeyboard("workbench keyboard", fmt.Errorf("window %#x: %w", window, resultError("MoveFocus", result)))
		}
		return
	}
	// default: SetFocus answers the earlier focus window, which may be none, and the focus that follows is the answer.
	procSetFocus.Call(window)
	// default: GetFocus answers 0 when the thread holds no focus and sets no error.
	if focus, _, _ := procGetFocus.Call(); focus != window {
		reportKeyboard("workbench keyboard", fmt.Errorf("the window %#x refused the keyboard; the window %#x holds it", window, focus))
	}
}

// FocusWorkbench gives the keyboard of window to the workbench, or records the move while a modal waits; the end of the modal runs it.
func (implementation) FocusWorkbench(window platform.Window) {
	if !windowExists(uintptr(window)) {
		reportKeyboard("workbench keyboard", fmt.Errorf("the move of the keyboard names no window: %#x", uintptr(window)))
		return
	}
	moveKeyboard(uintptr(window), "workbench keyboard")
}

// FocusSurface gives the keyboard of its window to surface: to the workbench of the window of the surface, because the host holds
// nothing that takes the keyboard, or records the move while a modal waits. A handle that names no surface host moves nothing.
func (implementation) FocusSurface(surface unsafe.Pointer) {
	host, err := surfaceOf(surface, "the keyboard")
	if err != nil {
		reportKeyboard("surface keyboard", err)
		return
	}
	moveKeyboard(host.top, "surface keyboard")
}

// moveKeyboard gives the keyboard of window to its workbench, or records the move while a modal keeps the keyboard; where names the
// operation in a failure.
func moveKeyboard(window uintptr, where string) {
	keyboard, err := keyboardOf(window)
	if err != nil {
		reportKeyboard(where, err)
		return
	}
	keyboards.Lock()
	keyboard.moved = true
	keyboards.Unlock()
	if !modalKeepsKeyboard(window, 0) {
		focusWorkbenchNow(window)
	}
}

// KeysDecided gives the keys of window that waited for the decision of its workbench, once no modal waits.
func (implementation) KeysDecided(window platform.Window) {
	if !windowExists(uintptr(window)) {
		reportKeyboard("workbench keyboard", fmt.Errorf("the decision of the keyboard names no window: %#x", uintptr(window)))
		return
	}
	endDecision(uintptr(window))
}

// KeysPageEnded gives the keys of window that waited for the decision of its workbench, which ended with its page.
func (implementation) KeysPageEnded(window platform.Window) {
	if !windowExists(uintptr(window)) {
		reportKeyboard("workbench keyboard", fmt.Errorf("the end of the page names no window: %#x", uintptr(window)))
		return
	}
	endDecision(uintptr(window))
}

// ModalHold lets the keys of window wait from the show of a modal until ModalHoldEnd. An open modal wait stays as it is.
func (implementation) ModalHold(window platform.Window) {
	if !windowExists(uintptr(window)) {
		reportKeyboard("modal keyboard", fmt.Errorf("the modal hold names no window: %#x", uintptr(window)))
		return
	}
	keyboard, err := keyboardOf(uintptr(window))
	if err != nil {
		reportKeyboard("modal keyboard", err)
		return
	}
	keyboards.Lock()
	keyboard.modal = true
	keyboards.Unlock()
}

// ModalHoldEnd ends the modal wait of window. Unless a modal took the keyboard, the keyboard goes to the last move that came while
// the modal waited, and the keys go once the decision does not wait either. A window without a modal wait changes nothing.
func (implementation) ModalHoldEnd(window platform.Window) {
	if !windowExists(uintptr(window)) {
		reportKeyboard("modal keyboard", fmt.Errorf("the end of the modal hold names no window: %#x", uintptr(window)))
		return
	}
	keyboards.Lock()
	keyboard := keyboards.of[uintptr(window)]
	// silent: a window without a modal wait has nothing to end.
	if keyboard == nil || !keyboard.modal {
		keyboards.Unlock()
		return
	}
	keyboard.modal = false
	moved, decision := keyboard.moved, keyboard.decision
	keyboards.Unlock()
	if moved && !modalKeepsKeyboard(uintptr(window), 0) {
		focusWorkbenchNow(uintptr(window))
	}
	if !decision {
		giveKeys(uintptr(window))
	}
}
