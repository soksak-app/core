//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"runtime"
	"sync"
	"syscall"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

// keyWait is how long a key may stay uncompleted before the next input reports it.
const keyWait = 10 * time.Second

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
	if message, ended := view.presses.interruption(pointer, phase, button); ended {
		done(platform.PointerInterrupted, platform.ButtonHeld{Pointer: pointer, Reason: message}, 0)
		return nil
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
		// The input of a person ends the press, so the hook that sees it is in place before the press opens.
		if err := watchPersons(); err != nil {
			return err
		}
		keysPressed(uintptr(window))
	}
	return pushInput(&view.queue, call, receiveWait, func(err error) {
		if err == nil {
			view.presses.delivered(pointer, phase, button, x, y)
		} else {
			logError("input.pointer", fmt.Sprint(err))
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
					logError("input.key", fmt.Sprint(err))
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
		logError("input.key", fmt.Sprint(err))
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
		logInfo("activation", "the system refused the foreground")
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
	waitForeground(view.window, foregroundOfUIThread, activateWait, func(err error) {
		if err != nil {
			done(err)
			return
		}
		if result := comCall(view.controller, controllerMoveFocus, 0); failedResult(result) { // COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC
			done(resultError("web view focus", result))
			return
		}
		done(nil)
	})
	return nil
}

// The input of a person ends every open synthetic press (docs/spec/exposure.md#named-pointers). The host sees it through a low-level
// mouse hook on a thread of its own: the system calls the hook for each mouse input of the session before it delivers the input to a
// window, and the hook only posts the input to the UI thread, so the input of a person waits for no work of the host. The raw input of
// mouse_watch_windows.go names no injected input, so it cannot tell the input of a person from the input that SendInput sends.

var (
	procSetWindowsHookExW = user32.NewProc("SetWindowsHookExW")
	procCallNextHookEx    = user32.NewProc("CallNextHookEx")
	procGetDpiForMonitor  = sys.NewLazySystemDLL("shcore.dll").NewProc("GetDpiForMonitor")
)

const (
	whMouseLL     = 14         // WH_MOUSE_LL
	llmhfInjected = 0x00000001 // LLMHF_INJECTED

	wmMouseMove   = 0x0200 // WM_MOUSEMOVE
	wmLButtonDown = 0x0201 // WM_LBUTTONDOWN
	wmRButtonDown = 0x0204 // WM_RBUTTONDOWN
	wmMButtonDown = 0x0207 // WM_MBUTTONDOWN
	wmMouseWheel  = 0x020A // WM_MOUSEWHEEL
	wmXButtonDown = 0x020B // WM_XBUTTONDOWN
	wmMouseHWheel = 0x020E // WM_MOUSEHWHEEL

	mdtEffectiveDPI = 0 // MDT_EFFECTIVE_DPI
)

// personMark is the extra information of the mouse inputs of diagnostics.input.person. SendInput marks every input that it inserts
// as injected, so this mark makes an injected input the input of a person; an injected input without it is the input of a program.
const personMark = 0x736F6B70 // "sokp"

// lowLevelMouse is MSLLHOOKSTRUCT: the point in screen pixels, the wheel and button data, the flags, the time and the extra
// information of a mouse input.
type lowLevelMouse struct {
	x, y              int32
	data, flags, time uint32
	extra             uintptr
}

// personAction is the action of the message of a mouse input in the message of an interruption; an up ends nothing, because it
// follows a down of the person, which ended the gestures already.
func personAction(message uintptr) (string, bool) {
	switch message {
	case wmLButtonDown:
		return "down of the left button", true
	case wmRButtonDown:
		return "down of the right button", true
	case wmMButtonDown, wmXButtonDown:
		return "down of the other button", true
	case wmMouseMove:
		return "move", true
	case wmMouseWheel, wmMouseHWheel:
		return "scroll", true
	}
	return "", false
}

// personHook is the procedure of the low-level mouse hook. It posts the action of a person to the UI thread and passes every input on.
var personHook = syscall.NewCallback(func(code, message, input uintptr) uintptr {
	if int32(code) >= 0 {
		// The system passes the MSLLHOOKSTRUCT of the input, valid during the call.
		event := *(**lowLevelMouse)(unsafe.Pointer(&input))
		action, acts := personAction(message)
		if acts && (event.flags&llmhfInjected == 0 || event.extra == personMark) {
			x, y := event.x, event.y
			if err := post(func() { interruptGestures(action, x, y) }); err != nil {
				logError("input inject", fmt.Sprintf("the %s of a person at the screen pixel (%d, %d) was not posted: %v", action, x, y, err))
			}
		}
	}
	// default: CallNextHookEx answers the result of the next hook, which this hook returns, and sets no error of its own.
	next, _, _ := procCallNextHookEx.Call(0, code, message, input)
	return next
})

// watchPersons installs the low-level mouse hook on a thread of its own, whose message loop the system calls the hook in. Call it on
// the UI thread, which the hook posts to.
var watchPersons = sync.OnceValue(func() error {
	started := make(chan error, 1)
	routine.Go("person-input", func() {
		runtime.LockOSThread()
		instance, _, err := procGetModuleHandleW.Call(0)
		if instance == 0 {
			started <- fmt.Errorf("the module of the person hook: %w", err)
			return
		}
		if hook, _, err := procSetWindowsHookExW.Call(whMouseLL, personHook, instance, 0); hook == 0 {
			started <- fmt.Errorf("the low-level mouse hook: %w", err)
			return
		}
		started <- nil
		for {
			var message windowMessage
			got, _, err := procGetMessageW.Call(uintptr(unsafe.Pointer(&message)), 0, 0, 0)
			if int32(got) <= 0 {
				// Only WM_QUIT or a failure ends the loop, and nothing asks this thread to quit.
				logError("input inject", fmt.Sprintf("the thread of the person hook ended: %v", err))
				return
			}
			// The result of a dispatch is the result of the window procedure; this thread has no window.
			procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message)))
		}
	})
	return <-started
})

// personPlace is the place of the action of a person at the screen pixel x, y for a gesture of the window gesture, and the point of
// the action in the points of the top-level window at the point, or in screen points outside the windows of the application.
func personPlace(gesture uintptr, x, y int32) (string, [2]float64, error) {
	pixel := screenPoint{x, y}
	// default: WindowFromPoint sets no error that GetLastError reads, so its value is the whole answer; 0 is a point without a window.
	hit, _, _ := procWindowFromPoint.Call(uintptr(uint32(x)) | uintptr(uint32(y))<<32)
	top := uintptr(0)
	if hit != 0 {
		root, _, err := procGetAncestor.Call(hit, gaRoot)
		if root == 0 {
			return "", [2]float64{}, fmt.Errorf("the window of %#x: %w", hit, err)
		}
		top = root
	}
	if top == 0 || windowProcess(top) != sys.GetCurrentProcessId() {
		// default: MonitorFromPoint with MONITOR_DEFAULTTONEAREST answers a monitor for every point and sets no error.
		monitor, _, _ := procMonitorFromPoint.Call(uintptr(uint32(x))|uintptr(uint32(y))<<32, monitorDefaultToNearest)
		var dpiX, dpiY uint32
		if result, _, _ := procGetDpiForMonitor.Call(monitor, mdtEffectiveDPI, uintptr(unsafe.Pointer(&dpiX)), uintptr(unsafe.Pointer(&dpiY))); failedResult(result) {
			return "", [2]float64{}, resultError("the DPI of the monitor", result)
		}
		scale := float64(dpiX) / pageDotsPerInch
		return "on the screen outside the windows of the application", [2]float64{float64(x) / scale, float64(y) / scale}, nil
	}
	if done, _, err := procScreenToClient.Call(top, uintptr(unsafe.Pointer(&pixel))); done == 0 {
		return "", [2]float64{}, fmt.Errorf("the point in the window %#x: %w", top, err)
	}
	scale, err := windowScale(top)
	if err != nil {
		return "", [2]float64{}, err
	}
	place := "in another window"
	if top == gesture {
		place = "in the window of the gesture"
	}
	return place, [2]float64{float64(pixel.x) / scale, float64(pixel.y) / scale}, nil
}

// interruptGestures ends every open synthetic press of the application for the action of a person at the screen pixel x, y: the web
// view of each press receives its release, the interruption is recorded, and the next drag or up of the press answers its message.
// Call it on the UI thread.
func interruptGestures(action string, x, y int32) {
	webviewsMu.Lock()
	var views []*nativeWebview
	for _, view := range webviews {
		if view.presses.holder != "" {
			views = append(views, view)
		}
	}
	webviewsMu.Unlock()
	for _, view := range views {
		var at string
		place, point, err := personPlace(view.window, x, y)
		if err != nil {
			// The gesture still ends, because the person comes first; the message names the screen pixel and the failure.
			at = fmt.Sprintf("at the screen pixel (%d, %d), whose place is unknown (%v)", x, y, err)
		} else {
			at = fmt.Sprintf("at (%g, %g) %s", point[0], point[1], place)
		}
		ended := view.presses.interrupt(func(pointer string, released [2]float64) string {
			return fmt.Sprintf("a person's %s %s ended the synthetic gesture of pointer %s, whose press was released at (%g, %g)",
				action, at, pointer, released[0], released[1])
		})
		for _, press := range ended {
			if err := view.queue.push(press.release, receiveWait, nil); err != nil {
				logError("input inject", fmt.Sprintf("the release of the press of pointer %s: %v", press.pointer, err))
			}
			// silent: a map of plain values always encodes. The record has the members of the record of macOS.
			record, _ := json.Marshal(map[string]any{"kind": "interruption", "pointer": press.pointer, "button": press.button,
				"message": press.message})
			logInfo("input inject", string(record))
		}
	}
}
