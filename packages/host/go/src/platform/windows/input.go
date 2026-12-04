//go:build windows

package windows

import (
	"fmt"
	"os"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// keyWait is how long a key may stay uncompleted before the next input reports it.
const keyWait = 10 * time.Second

// activateStep is how often an activation reads the foreground window.
const activateStep = 20 * time.Millisecond

// receiveWait is the time that a press or a release waits for the web view to receive it, and activateWait the time that an
// activation waits for the foreground. They are time limits of the Windows host, which no Windows machine verifies (F584-6).
const (
	receiveWait  = 2 * time.Second
	activateWait = 5 * time.Second
)

// InjectPointer delivers a pointer input through the DevTools protocol of the web view of the window. It uses no real pointer and no
// system focus, so a window behind others takes it. Call it on the UI thread.
func (implementation) InjectPointer(window platform.Window, pointer string, x, y float64, phase, button int, deltaX, deltaY float64, clicks int, done func(platform.PointerResult, platform.ButtonHeld, uintptr)) error {
	view, err := webviewOf(uintptr(window))
	if err != nil {
		return err
	}
	call, result := view.presses.call(pointer, x, y, phase, button, deltaX, deltaY, clicks)
	if result == platform.PointerHeld {
		done(result, platform.ButtonHeld{Pointer: view.presses.holder, Reason: pointerHeldReason}, 0)
		return nil
	}
	if result != platform.PointerDelivered {
		done(result, platform.ButtonHeld{}, 0)
		return nil
	}
	// A press of the window ends the wait for the decision of the workbench, so the keys that waited go before the press
	// (docs/spec/native-surfaces.md#keyboard-of-a-surface).
	if phase == phasePress {
		keysPressed(uintptr(window))
	}
	return pushInput(&view.queue, call, receiveWait, func(err error) {
		if err == nil {
			view.presses.delivered(pointer, phase, button)
		} else {
			fmt.Fprintf(os.Stderr, "input.pointer: %v\n", err)
		}
		// The web view of a Windows window holds the whole page; no native web view of a surface receives a press.
		done(pointerResult(err), platform.ButtonHeld{}, 0)
	})
}

// InjectText queues one step of a composition through the DevTools protocol of the web view of the window (textCalls), which gives
// it to the focused element of the page in any window, as the input method gives it. The next input reports a call that failed,
// because this call answers on the UI thread before the call ends. Call it on the UI thread.
func (implementation) InjectText(window platform.Window, phase int, text string, selectionStart, selectionLength, replacementStart,
	replacementLength int) (platform.PointerResult, error) {
	view, err := webviewOf(uintptr(window))
	if err != nil {
		return platform.PointerRejected, err
	}
	calls, marked, result := textCalls(phase, text, selectionStart, selectionLength, replacementStart, replacementLength, view.marked)
	if result != platform.PointerDelivered {
		return result, nil
	}
	for _, call := range calls {
		if err := pushInput(&view.queue, call, keyWait, nil); err != nil {
			return platform.PointerRejected, err
		}
	}
	view.marked = marked
	return platform.PointerDelivered, nil
}

// InjectKey delivers a key input. In the foreground window it gives the system the keys of a person (system_keys.go), while another
// window of the application is the foreground window it refuses the key, and in an application that is not active it queues the key
// through the DevTools protocol of the web view of the window; the next input reports a protocol call that failed, because this call
// answers on the UI thread before the call ends. While the keys of the window wait, the key waits with them
// and goes when the wait ends (keyboard.go). Call it on the UI thread.
func (implementation) InjectKey(window platform.Window, key, text string, modifiers uint, down bool) (platform.PointerResult, string, error) {
	view, err := webviewOf(uintptr(window))
	if err != nil {
		return platform.PointerRejected, "", err
	}
	switch foregroundKeyRoute(uintptr(window)) {
	case keyBySystem:
		events, result := systemKeys(key, text, modifiers, down)
		if result != platform.PointerDelivered {
			// systemKeys refuses only a key name that it does not know.
			return result, "unknown key name", nil
		}
		if keysWait(uintptr(window)) {
			waitKey(uintptr(window), func() {
				if err := sendKeys(events); err != nil {
					fmt.Fprintf(os.Stderr, "input.key: %v\n", err)
				}
			})
			return platform.PointerDelivered, "", nil
		}
		if err := sendKeys(events); err != nil {
			return platform.PointerRejected, "", err
		}
		return platform.PointerDelivered, "", nil
	case keyRefused:
		return platform.PointerInactive, notKeyWindowReason, nil
	}
	call, result := keyCall(key, text, modifiers, down)
	if result != platform.PointerDelivered {
		// keyCall refuses only a key name that it does not know.
		return result, "unknown key name", nil
	}
	if keysWait(uintptr(window)) {
		waitKey(uintptr(window), func() { deliverWaitedKey(uintptr(window), call) })
		return platform.PointerDelivered, "", nil
	}
	if err := pushInput(&view.queue, call, keyWait, nil); err != nil {
		return platform.PointerRejected, "", err
	}
	return platform.PointerDelivered, "", nil
}

// deliverWaitedKey queues a key that waited to the web view that the window has when the wait ends; a key that cannot go is reported.
func deliverWaitedKey(window uintptr, call devToolsCall) {
	view, err := webviewOf(window)
	if err == nil {
		err = pushInput(&view.queue, call, keyWait, nil)
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "input.key: %v\n", err)
	}
}

// VirtualKeyEnd ends the virtual key window, the web view whose page the DevTools protocol makes count as active, with the reason of its
// ender; without one it does nothing (endVirtualKey). Call it on the UI thread.
func (implementation) VirtualKeyEnd(reason string) error {
	return endVirtualKey(reason, keyWait)
}

// foregroundAsked records that the system refused the foreground that ActivateWindow asked for, as the record native.record.info of
// both hosts. The refusal is no failure: a run that a person checks asks for the foreground, and the wait of ActivateWindow answers
// whether it came.
func foregroundAsked(set bool) {
	if !set {
		platform.RecordNative("info", "native.record.info", map[string]any{"where": "activation", "text": "the system refused the foreground"})
	}
}

// ActivateWindow asks the system for the foreground and gives the web view the focus. Input does not need it: a run that a person checks
// asks for it. The system refuses a process that is not in front, and that refusal is the answer after timeout. Call it on the UI thread.
func (implementation) ActivateWindow(window platform.Window, _, _ float64, done func(error)) error {
	view, err := webviewOf(uintptr(window))
	if err != nil {
		return err
	}
	// default: SetForegroundWindow answers whether it set the foreground and sets no error, so its answer is the whole condition.
	set, _, _ := procSetForegroundWindow.Call(view.window)
	foregroundAsked(set != 0)
	deadline := time.Now().Add(activateWait)
	var check func()
	check = func() {
		// default: GetForegroundWindow sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
		foreground, _, _ := procGetForegroundWindow.Call()
		switch {
		case foreground == view.window:
			if result := comCall(view.controller, controllerMoveFocus, 0); failedResult(result) { // COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC
				done(resultError("web view focus", result))
				return
			}
			done(nil)
		case time.Now().After(deadline):
			done(fmt.Errorf("the system did not give the window the foreground within %s", activateWait))
		default:
			afterOnUIThread(activateStep, check)
		}
	}
	check()
	return nil
}
