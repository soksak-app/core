//go:build windows

package windows

import (
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	dwmapi                    = sys.NewLazySystemDLL("dwmapi.dll")
	procDwmSetWindowAttribute = dwmapi.NewProc("DwmSetWindowAttribute")
)

// The attributes of the desktop window manager that this package sets (dwmapi.h).
const (
	dwmwaTransitionsForceDisabled = 3
	dwmwaUseImmersiveDarkMode     = 20
)

// InstantWindowResize changes nothing for the process. Windows sends a window its new size at once, and the animation of a maximize or
// a minimize is a transition of the desktop window manager that each window has on its own, so no setting before the first window
// shortens it; the preparation of each window turns its transitions off (docs/spec/hosts.md#windows-state).
func (implementation) InstantWindowResize() error {
	return nil
}

// PrepareWindow turns the maximize and minimize transitions of the desktop window manager off for the window, so a maximize does not
// show the transition that stretches the picture of the window. The host prepares a window before its first show; a window keeps the
// attribute, so a later preparation changes nothing. The size of the main web view follows the window without a correction, because
// the framework places the web view in the client area of its window. Call it on the UI thread.
func (implementation) PrepareWindow(window platform.Window) error {
	return prepareWindow(uintptr(window))
}

// prepareWindow turns the transitions of window off.
func prepareWindow(window uintptr) error {
	if err := setWindowFlag(window, dwmwaTransitionsForceDisabled, true, "DWMWA_TRANSITIONS_FORCEDISABLED"); err != nil {
		return fmt.Errorf("window preparation: %w", err)
	}
	return nil
}

// setWindowFlag sets a BOOL attribute of the desktop window manager of window; name names the attribute in an error.
func setWindowFlag(window uintptr, attribute uint32, on bool, name string) error {
	value := int32(0)
	if on {
		value = 1
	}
	// default: DwmSetWindowAttribute reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmSetWindowAttribute.Call(window, uintptr(attribute), uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value)); failedResult(result) {
		return resultError("DwmSetWindowAttribute("+name+")", result)
	}
	return nil
}

// setDarkCaption draws the caption and the frame of window in the dark or the light colors.
func setDarkCaption(window uintptr, dark bool) error {
	return setWindowFlag(window, dwmwaUseImmersiveDarkMode, dark, "DWMWA_USE_IMMERSIVE_DARK_MODE")
}
