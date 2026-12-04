//go:build windows

package windows

// The observations of the first responder, the cursor and the sheets of a window on Windows. The first responder of a window is the
// window that holds the keyboard focus inside it, as the facts of the window read it (focusIn): an out-of-context WinEvent hook of
// EVENT_OBJECT_FOCUS of every process, which the message loop of the UI thread delivers, calls the change of the observation of the
// window whose descendant took the focus, also a window of the browser process of a WebView2. Windows attaches no sheet to a window and
// sets no cursor for a virtual key window, so their observations hold the change and never call it, and the facts report both as null.

import (
	"fmt"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var procUnhookWinEvent = user32.NewProc("UnhookWinEvent")

// eventObjectFocus is EVENT_OBJECT_FOCUS (winuser.h).
const eventObjectFocus = 0x8005

// observation is an observation of a window. hook is the WinEvent hook of a responder observation, 0 for the other kinds. Only the
// latest observation of a kind of a window calls its change.
type observation struct {
	kind    string
	window  uintptr
	changed func()
	hook    uintptr
}

// observations holds each observation that has not ended, by its address, and the latest observation of each kind of each window.
var observations = struct {
	sync.Mutex
	of     map[unsafe.Pointer]*observation
	latest map[string]map[uintptr]*observation
}{of: map[unsafe.Pointer]*observation{}, latest: map[string]map[uintptr]*observation{}}

// observe starts an observation of kind of window and returns it; an existing observation of the same kind of the window stops calling
// back, and its owner still ends it.
func observe(kind string, window uintptr, changed func(), hook func() (uintptr, error)) (unsafe.Pointer, error) {
	if !windowExists(window) {
		return nil, fmt.Errorf("the %s of the window %#x cannot be observed: the window is gone", kind, window)
	}
	made := &observation{kind: kind, window: window, changed: changed}
	if hook != nil {
		installed, err := hook()
		if err != nil {
			return nil, fmt.Errorf("the %s of the window %#x cannot be observed: %w", kind, window, err)
		}
		made.hook = installed
	}
	address := unsafe.Pointer(made)
	observations.Lock()
	defer observations.Unlock()
	if observations.latest[kind] == nil {
		observations.latest[kind] = map[uintptr]*observation{}
	}
	// An earlier observation of the kind of the window stays until its owner ends it and calls its change no more.
	observations.latest[kind][window] = made
	observations.of[address] = made
	return address, nil
}

// endObservation ends an observation once: its hook is removed, so its change is not called again. It does not use the window.
func endObservation(address unsafe.Pointer) {
	observations.Lock()
	ended := observations.of[address]
	delete(observations.of, address)
	if ended != nil && observations.latest[ended.kind][ended.window] == ended {
		delete(observations.latest[ended.kind], ended.window)
	}
	observations.Unlock()
	if ended == nil || ended.hook == 0 {
		return
	}
	// default: UnhookWinEvent of a hook that this observation installed fails only for a hook that is gone, which calls nothing more.
	procUnhookWinEvent.Call(ended.hook)
}

// focusHook installs the hook of the focus changes of every process, which the message loop of the calling thread delivers.
func focusHook() (uintptr, error) {
	hook, _, err := procSetWinEventHook.Call(eventObjectFocus, eventObjectFocus, 0, focusChangedCallback, 0, 0, winEventOutOfContext)
	if hook == 0 {
		return 0, fmt.Errorf("SetWinEventHook(EVENT_OBJECT_FOCUS): %w", err)
	}
	return hook, nil
}

// focusChanged calls the change of the latest responder observation of the window whose descendant window took the focus.
func focusChanged(hook, focused uintptr) {
	if focused == 0 {
		return
	}
	// default: GetAncestor of a window answers its root, and 0 for a window that is gone, which no observation names.
	root, _, _ := procGetAncestor.Call(focused, gaRoot)
	observations.Lock()
	latest := observations.latest["first responder"][root]
	observations.Unlock()
	// Each observation has a hook of its own, so only the hook of the latest observation of the window calls its change.
	if latest != nil && latest.hook == hook {
		latest.changed()
	}
}

var focusChangedCallback = syscall.NewCallback(func(hook, _, window, _, _, _, _ uintptr) uintptr {
	focusChanged(hook, window)
	return 0
})

// ObserveResponder calls changed on the UI thread after each change of the window that holds the keyboard focus inside the window.
// Call it on the UI thread, whose message loop delivers the changes.
func (implementation) ObserveResponder(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("first responder", uintptr(window), changed, focusHook)
}

func (implementation) EndResponderObservation(observation unsafe.Pointer) {
	endObservation(observation)
}

// ObserveCursor returns an observation that never calls changed: Windows has no virtual key window, so the window has no cursor that
// the application set for it (docs/spec/exposure.md#virtual-key-window).
func (implementation) ObserveCursor(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("cursor", uintptr(window), changed, nil)
}

func (implementation) EndCursorObservation(observation unsafe.Pointer) { endObservation(observation) }

// ObserveSheet returns an observation that never calls changed: Windows attaches no sheet to a window, and a dialog is a top-level
// window of its own that the facts count among the windows that the window owns.
func (implementation) ObserveSheet(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("sheet", uintptr(window), changed, nil)
}

func (implementation) EndSheetObservation(observation unsafe.Pointer) { endObservation(observation) }
