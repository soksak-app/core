//go:build windows && diagnostics

package windows

// The action of a person is delivered through SendInput, the input of the system: the system puts the mouse input in its input stream
// as the driver of a mouse does, moves the system cursor and delivers each event to the window under the pointer, as it delivers the
// mouse of a person. Windows has no call that hands one window a mouse event as the input of a person: a posted WM_LBUTTONDOWN passes
// neither the input stream nor the hit test of the system, and the web view of the window runs in its own process.

import (
	"errors"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	procSendInput      = user32.NewProc("SendInput")
	errPersonAction    = errors.New("action must be press, move or scroll")
	errPersonNotShown  = errors.New("the window is not shown")
	errPersonNotKey    = errors.New("a press of a person reaches only the key window")
	errPersonNoDesktop = errors.New("the virtual desktop has no size")
)

const (
	inputMouse = 0 // INPUT_MOUSE

	mouseMove        = 0x0001 // MOUSEEVENTF_MOVE
	mouseLeftDown    = 0x0002 // MOUSEEVENTF_LEFTDOWN
	mouseLeftUp      = 0x0004 // MOUSEEVENTF_LEFTUP
	mouseWheel       = 0x0800 // MOUSEEVENTF_WHEEL
	mouseVirtualDesk = 0x4000 // MOUSEEVENTF_VIRTUALDESK
	mouseAbsolute    = 0x8000 // MOUSEEVENTF_ABSOLUTE

	// wheelDelta is WHEEL_DELTA, one notch of the wheel of a mouse.
	wheelDelta = 120

	smXVirtualScreen  = 76 // SM_XVIRTUALSCREEN
	smYVirtualScreen  = 77 // SM_YVIRTUALSCREEN
	smCxVirtualScreen = 78 // SM_CXVIRTUALSCREEN
	smCyVirtualScreen = 79 // SM_CYVIRTUALSCREEN
)

// desktop is the virtual desktop, the rectangle of every display, in pixels.
type desktop struct{ left, top, width, height int32 }

// personEvent is one mouse input of an action of a person: dx and dy are the absolute coordinates of the virtual desktop, from 0 to
// 65535, data the wheel distance and flags the MOUSEEVENTF flags.
type personEvent struct {
	dx, dy int32
	data   int32
	flags  uint32
}

// systemMouseInput is INPUT with MOUSEINPUT in its union, which the alignment of its dwExtraInfo places at offset 8.
type systemMouseInput struct {
	kind      uint32
	_         uint32
	dx, dy    int32
	mouseData uint32
	flags     uint32
	time      uint32
	extra     uintptr
}

// absolute is the coordinate from 0 to 65535 of the pixel at offset from the origin of a virtual desktop length pixels long. The
// system maps the coordinate n to the pixel n * length / 65536, rounded down, so the smallest n of the pixel is that quotient rounded up.
func absolute(offset, length int32) int32 {
	n := (int64(offset)*65536 + int64(length) - 1) / int64(length)
	return int32(min(max(n, 0), 65535))
}

// personEvents are the inputs of action at the screen pixel x, y of the virtual desktop: a move to the point, then for press the
// down and the up of the left button, and for scroll one notch of the wheel toward the person, which scrolls the content down as the
// scroll of the other systems does. The pointer comes to the point first, as the mouse of a person moves before it presses.
func personEvents(action string, x, y int32, screen desktop) ([]personEvent, error) {
	if action != "press" && action != "move" && action != "scroll" {
		return nil, errPersonAction
	}
	if screen.width <= 0 || screen.height <= 0 {
		return nil, errPersonNoDesktop
	}
	at := personEvent{dx: absolute(x-screen.left, screen.width), dy: absolute(y-screen.top, screen.height)}
	const place = mouseMove | mouseAbsolute | mouseVirtualDesk
	move := at
	move.flags = place
	events := []personEvent{move}
	switch action {
	case "press":
		down, up := at, at
		down.flags, up.flags = place|mouseLeftDown, place|mouseLeftUp
		events = append(events, down, up)
	case "scroll":
		wheel := at
		wheel.flags, wheel.data = place|mouseWheel, -wheelDelta
		events = append(events, wheel)
	}
	return events, nil
}

// personRefusal is the refusal of action in a window: a window that is not shown takes no action, and a press only in the foreground
// window, the key window of Windows, because the system activates a window that a person presses.
func personRefusal(action string, shown, foreground bool) error {
	switch {
	case !shown:
		return errPersonNotShown
	case action == "press" && !foreground:
		return errPersonNotKey
	}
	return nil
}

// virtualDesktop reads the rectangle of every display.
func virtualDesktop() desktop {
	metric := func(index uintptr) int32 {
		// default: GetSystemMetrics answers 0 when it fails and GetLastError gives no extended error information; a width or a height
		// of 0 is refused by personEvents.
		value, _, _ := procGetSystemMetrics.Call(index)
		return int32(value)
	}
	return desktop{metric(smXVirtualScreen), metric(smYVirtualScreen), metric(smCxVirtualScreen), metric(smCyVirtualScreen)}
}

// screenPixel is the screen pixel of the point x, y of the content of window, in points as input.pointer takes them.
func screenPixel(window uintptr, x, y float64) (int32, int32, error) {
	origin := [2]int32{}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		return 0, 0, fmt.Errorf("window %#x client origin: %w", window, err)
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, 0, err
	}
	return origin[0] + int32(x*scale), origin[1] + int32(y*scale), nil
}

// DispatchPersonInput delivers a press, a move or a scroll of a person at the point x, y of the content of the window through the
// input of the system (docs/spec/endpoint.md). It answers after the system took the inputs into its input stream. Call it on the UI
// thread.
func (implementation) DispatchPersonInput(window platform.Window, action string, x, y float64) error {
	handle := uintptr(window)
	if action != "press" && action != "move" && action != "scroll" {
		return errPersonAction
	}
	// default: IsWindowVisible sets no error that GetLastError reads, so its value is the whole answer.
	visible, _, _ := procIsWindowVisible.Call(handle)
	// default: IsIconic sets no error that GetLastError reads, so its value is the whole answer.
	minimized, _, _ := procIsIconic.Call(handle)
	// default: GetForegroundWindow sets no error that GetLastError reads, so its value is the whole answer.
	foreground, _, _ := procGetForegroundWindow.Call()
	if err := personRefusal(action, visible != 0 && minimized == 0, foreground == handle); err != nil {
		return err
	}
	pixelX, pixelY, err := screenPixel(handle, x, y)
	if err != nil {
		return err
	}
	events, err := personEvents(action, pixelX, pixelY, virtualDesktop())
	if err != nil {
		return err
	}
	inputs := make([]systemMouseInput, len(events))
	for i, event := range events {
		inputs[i] = systemMouseInput{kind: inputMouse, dx: event.dx, dy: event.dy, mouseData: uint32(event.data), flags: event.flags}
	}
	sent, _, err := procSendInput.Call(uintptr(len(inputs)), uintptr(unsafe.Pointer(&inputs[0])), unsafe.Sizeof(inputs[0]))
	if int(sent) != len(inputs) {
		// The system refuses the input of a process whose integrity is below that of the foreground window (UIPI) without a reason.
		return fmt.Errorf("SendInput inserted %d of the %d inputs of the action of a person: %w", sent, len(inputs), err)
	}
	return nil
}
