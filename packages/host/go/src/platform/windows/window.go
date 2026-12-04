//go:build windows

package windows

import (
	"fmt"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	dwmapi                    = sys.NewLazySystemDLL("dwmapi.dll")
	procDwmSetWindowAttribute = dwmapi.NewProc("DwmSetWindowAttribute")
	procEnumWindows           = user32.NewProc("EnumWindows")
	procMonitorFromWindow     = user32.NewProc("MonitorFromWindow")
	procMonitorFromPoint      = user32.NewProc("MonitorFromPoint")
	procGetMonitorInfoW       = user32.NewProc("GetMonitorInfoW")
	procGetWindowRect         = user32.NewProc("GetWindowRect")
	procSetWindowPos          = user32.NewProc("SetWindowPos")
)

// The attributes of the desktop window manager that this package sets or reads (dwmapi.h), and the value of DWMWA_CLOAKED for a window
// that its application cloaked.
const (
	dwmwaTransitionsForceDisabled = 3
	dwmwaCloak                    = 13
	dwmwaCloaked                  = 14
	dwmwaUseImmersiveDarkMode     = 20
	dwmCloakedApp                 = 1
)

// The flags of MonitorFromWindow and MonitorFromPoint, and of SetWindowPos.
const (
	monitorDefaultToPrimary = 1
	monitorDefaultToNearest = 2
	swpNoSize               = 0x0001
	swpNoZOrder             = 0x0004
	swpNoActivate           = 0x0010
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

// setCloaked cloaks window or ends its cloak. The desktop window manager composes no picture of a cloaked window, while the window
// counts as shown for the system and for the WebView2 in it, which draws its page.
func setCloaked(window uintptr, cloaked bool) error {
	return setWindowFlag(window, dwmwaCloak, cloaked, "DWMWA_CLOAK")
}

// rect is a RECT of the system.
type rect struct{ left, top, right, bottom int32 }

// monitorInfo is a MONITORINFO of the system.
type monitorInfo struct {
	size          uint32
	monitor, work rect
	flags         uint32
}

// centeredOrigin is the origin of a frame of width and height centered in work. A frame higher than the work area keeps its top edge at
// the top of the work area, so its caption stays in the work area.
func centeredOrigin(work rect, width, height int32) (x, y int32) {
	return work.left + (work.right-work.left-width)/2, work.top + max(0, (work.bottom-work.top-height)/2)
}

// frontSearch is the state of an enumeration of frontWindow, which EnumWindows runs on the calling thread before it returns.
var frontSearch struct {
	mu             sync.Mutex
	exclude, found uintptr
	process        uint32
}

// frontCandidate takes the first top-level window, in the order from the front, that belongs to this process, is shown, is not minimized
// and is not the excluded window, and ends the enumeration there.
var frontCandidate = syscall.NewCallback(func(window, _ uintptr) uintptr {
	if window == frontSearch.exclude {
		return 1
	}
	var process uint32
	// A window that closed during the enumeration names no process and is skipped.
	if _, err := sys.GetWindowThreadProcessId(sys.HWND(window), &process); err != nil || process != frontSearch.process {
		return 1
	}
	// default: IsWindowVisible sets no error that GetLastError reads, so its value is the whole answer.
	visible, _, _ := procIsWindowVisible.Call(window)
	// default: IsIconic sets no error that GetLastError reads, so its value is the whole answer.
	iconic, _, _ := procIsIconic.Call(window)
	if visible == 0 || iconic != 0 {
		return 1
	}
	frontSearch.found = window
	return 0
})

// frontWindow returns the frontmost shown window of this process other than exclude, or 0 when the process shows no other window. A
// cloaked window counts as shown, as a window that waits for its reveal is placed on the screen.
func frontWindow(exclude uintptr) (uintptr, error) {
	frontSearch.mu.Lock()
	defer frontSearch.mu.Unlock()
	frontSearch.exclude, frontSearch.found, frontSearch.process = exclude, 0, sys.GetCurrentProcessId()
	if completed, _, err := procEnumWindows.Call(frontCandidate, 0); completed == 0 && frontSearch.found == 0 {
		return 0, fmt.Errorf("window enumeration: %w", err)
	}
	return frontSearch.found, nil
}

// placementMonitor is the monitor that holds the most of front, or the primary monitor when front is 0.
func placementMonitor(front uintptr) uintptr {
	if front == 0 {
		// default: MonitorFromPoint with MONITOR_DEFAULTTOPRIMARY answers a monitor for every point and sets no error.
		monitor, _, _ := procMonitorFromPoint.Call(0, monitorDefaultToPrimary)
		return monitor
	}
	// default: MonitorFromWindow with MONITOR_DEFAULTTONEAREST answers a monitor for every window and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(front, monitorDefaultToNearest)
	return monitor
}

// workArea returns the work area of monitor: the monitor without the taskbar and the bars that applications reserve.
func workArea(monitor uintptr) (rect, error) {
	info := monitorInfo{size: uint32(unsafe.Sizeof(monitorInfo{}))}
	if read, _, err := procGetMonitorInfoW.Call(monitor, uintptr(unsafe.Pointer(&info))); read == 0 {
		return rect{}, fmt.Errorf("monitor %#x: %w", monitor, err)
	}
	return info.work, nil
}

// windowRect returns the frame of window in screen coordinates.
func windowRect(window uintptr) (rect, error) {
	var frame rect
	if read, _, err := procGetWindowRect.Call(window, uintptr(unsafe.Pointer(&frame))); read == 0 {
		return rect{}, fmt.Errorf("window %#x frame: %w", window, err)
	}
	return frame, nil
}

// PlaceNewWindow centers a new window, before it shows, in the work area of the monitor of the frontmost shown window of this process,
// or of the primary monitor when the process shows no other window. A framework places a new window where the system puts it, which
// for a process with windows on several monitors need not be the monitor of its front window. The host moves or sizes the window after
// this call when it restores a stored frame. Call it on the UI thread.
func (implementation) PlaceNewWindow(window platform.Window) error {
	if err := placeNewWindow(uintptr(window)); err != nil {
		return fmt.Errorf("new window placement: %w", err)
	}
	return nil
}

func placeNewWindow(window uintptr) error {
	front, err := frontWindow(window)
	if err != nil {
		return err
	}
	work, err := workArea(placementMonitor(front))
	if err != nil {
		return err
	}
	frame, err := windowRect(window)
	if err != nil {
		return err
	}
	x, y := centeredOrigin(work, frame.right-frame.left, frame.bottom-frame.top)
	if moved, _, err := procSetWindowPos.Call(window, 0, uintptr(x), uintptr(y), 0, 0, swpNoSize|swpNoZOrder|swpNoActivate); moved == 0 {
		return fmt.Errorf("window %#x move: %w", window, err)
	}
	return nil
}
