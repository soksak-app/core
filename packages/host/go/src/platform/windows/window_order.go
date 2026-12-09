//go:build windows

package windows

import (
	"errors"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// hwndBottom is the place of SetWindowPos behind every window of its level.
const hwndBottom = 1

// orderedIn reports whether the window is on the screen: visible and not minimized.
func orderedIn(window uintptr) bool {
	// default: IsWindowVisible and IsIconic set no error that GetLastError reads, so their values are the whole answer.
	visible, _, _ := procIsWindowVisible.Call(window)
	minimized, _, _ := procIsIconic.Call(window)
	return visible != 0 && minimized == 0
}

// order places the window at the front or the back of the windows of its level without activating it (host.window.raise and
// host.window.lower).
func order(window platform.Window, place uintptr) error {
	handle := uintptr(window)
	if !orderedIn(handle) {
		return errors.New("the window is gone or not ordered in")
	}
	if placed, _, err := procSetWindowPos.Call(handle, place, 0, 0, 0, 0, swpNoSize|swpNoMove|swpNoActivate); placed == 0 {
		return err
	}
	return nil
}

func (implementation) RaiseWindow(window platform.Window) error {
	return order(window, hwndTop)
}

func (implementation) LowerWindow(window platform.Window) error {
	return order(window, hwndBottom)
}

// MinimizeWindow minimizes the window with SW_MINIMIZE or restores it with SW_RESTORE; a window already in that state stays as it
// is. The occlusion observation reports the change.
func (implementation) MinimizeWindow(window platform.Window, minimized bool) error {
	handle := uintptr(window)
	if visible, _, _ := procIsWindowVisible.Call(handle); visible == 0 {
		return errors.New("the window is gone")
	}
	iconic, _, _ := procIsIconic.Call(handle)
	command := minimizeCommand(minimized, iconic != 0)
	if command != 0 {
		// default: ShowWindow answers whether the window was visible before, not a failure.
		procShowWindow.Call(handle, uintptr(command))
	}
	return nil
}
