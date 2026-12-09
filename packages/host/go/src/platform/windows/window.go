//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strings"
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
	procGetThreadDesktop      = user32.NewProc("GetThreadDesktop")
	procOpenInputDesktop      = user32.NewProc("OpenInputDesktop")
	procCloseDesktop          = user32.NewProc("CloseDesktop")
	procGetUserObjectInfoW    = user32.NewProc("GetUserObjectInformationW")
)

// The index UOI_NAME of GetUserObjectInformationW and the access DESKTOP_READOBJECTS of OpenInputDesktop (winuser.h).
const (
	uoiName            = 2
	desktopReadObjects = 0x0001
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

// The state of a window that its facts read (winuser.h, dwmapi.h).
const (
	monitorDefaultToNull                 = 0
	gwOwner                              = 4
	gwlExStyle                           = ^uintptr(19) // GWL_EXSTYLE, -20
	wsExTopmost                          = 0x00000008
	enumCurrentSettings                  = ^uintptr(0) // ENUM_CURRENT_SETTINGS, -1
	webviewGetBrowserPid                 = 37
	controller2GetDefaultBackgroundColor = 26
)

var (
	procDwmGetWindowAttribute = dwmapi.NewProc("DwmGetWindowAttribute")
	procGetClientRect         = user32.NewProc("GetClientRect")
	procIsZoomed              = user32.NewProc("IsZoomed")
	procGetWindow             = user32.NewProc("GetWindow")
	procGetWindowLongPtrW     = user32.NewProc("GetWindowLongPtrW")
	procGetGUIThreadInfo      = user32.NewProc("GetGUIThreadInfo")
	procGetFocus              = user32.NewProc("GetFocus")
	procGetClassNameW         = user32.NewProc("GetClassNameW")
	procEnumDisplayMonitors   = user32.NewProc("EnumDisplayMonitors")
	procGetMonitorInfoExW     = user32.NewProc("GetMonitorInfoW")
	procEnumDisplaySettingsW  = user32.NewProc("EnumDisplaySettingsW")
	procIntersectRect         = user32.NewProc("IntersectRect")
)

// windowExists reports whether window names a window.
func windowExists(window uintptr) bool {
	// default: IsWindow sets no error that GetLastError reads, so its value is the whole answer.
	exists, _, _ := procIsWindow.Call(window)
	return exists != 0
}

// cloaked reports whether the desktop window manager composes no picture of window: its application, the shell or the system cloaked it.
func cloaked(window uintptr) (bool, error) {
	var value uint32
	// default: DwmGetWindowAttribute reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmGetWindowAttribute.Call(window, dwmwaCloaked, uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value)); failedResult(result) {
		return false, resultError("DwmGetWindowAttribute(DWMWA_CLOAKED)", result)
	}
	return value != 0, nil
}

// onScreen reports whether some part of window can show on the screen: the window is shown, not minimized, not cloaked, and on a
// monitor. Windows reports no cover of a window by other windows, so a window that other windows cover counts as on the screen.
func onScreen(window uintptr) (bool, error) {
	if !windowExists(window) {
		return false, fmt.Errorf("the window %#x is gone", window)
	}
	// default: IsWindowVisible and IsIconic set no error that GetLastError reads, so their values are the whole answer.
	visible, _, _ := procIsWindowVisible.Call(window)
	// default: as IsWindowVisible.
	iconic, _, _ := procIsIconic.Call(window)
	if visible == 0 || iconic != 0 {
		return false, nil
	}
	hidden, err := cloaked(window)
	if err != nil || hidden {
		return false, err
	}
	// default: MonitorFromWindow with MONITOR_DEFAULTTONULL answers 0 for a window on no monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNull)
	return monitor != 0, nil
}

// WindowOnScreen reports whether some part of the window can show on the screen (onScreen). Call it on the UI thread.
func (implementation) WindowOnScreen(window platform.Window) (bool, error) {
	shown, err := onScreen(uintptr(window))
	if err != nil {
		return false, fmt.Errorf("window on screen: %w", err)
	}
	return shown, nil
}

// windowScale is the scale of window: its DPI over the 96 DPI of a scale of 1.
func windowScale(window uintptr) (float64, error) {
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(window)
	if dpi == 0 {
		return 0, fmt.Errorf("the window %#x has no DPI", window)
	}
	return float64(dpi) / 96, nil
}

// contentSize is the size of the client area of window in points, its pixels divided by its scale.
func contentSize(window uintptr) (width, height float64, err error) {
	var client rect
	if read, _, err := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); read == 0 {
		return 0, 0, fmt.Errorf("the window %#x has no client area: %w", window, err)
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, 0, err
	}
	return float64(client.right-client.left) / scale, float64(client.bottom-client.top) / scale, nil
}

// WindowContentSize returns the size of the client area of the window in points. Call it on the UI thread.
func (implementation) WindowContentSize(window platform.Window) (width, height float64, err error) {
	width, height, err = contentSize(uintptr(window))
	if err != nil {
		return 0, 0, fmt.Errorf("window content size: %w", err)
	}
	return width, height, nil
}

// monitorInfoEx is a MONITORINFOEXW of the system.
type monitorInfoEx struct {
	monitorInfo
	device [32]uint16
}

// displayMonitors collects the monitors of an enumeration of monitors, which EnumDisplayMonitors runs on the calling thread.
var displayMonitors struct {
	sync.Mutex
	found []uintptr
}

var addDisplayMonitor = syscall.NewCallback(func(monitor, _, _, _ uintptr) uintptr {
	displayMonitors.found = append(displayMonitors.found, monitor)
	return 1
})

// displayIndex is the index of the monitor that holds the most of window among the monitors in the order of EnumDisplayMonitors, or
// nil when no monitor holds it.
func displayIndex(window uintptr) (*int, error) {
	// default: MonitorFromWindow with MONITOR_DEFAULTTONULL answers 0 for a window on no monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNull)
	if monitor == 0 {
		return nil, nil
	}
	displayMonitors.Lock()
	defer displayMonitors.Unlock()
	displayMonitors.found = nil
	if listed, _, err := procEnumDisplayMonitors.Call(0, 0, addDisplayMonitor, 0); listed == 0 {
		return nil, fmt.Errorf("monitor enumeration: %w", err)
	}
	for index, each := range displayMonitors.found {
		if each == monitor {
			return &index, nil
		}
	}
	return nil, fmt.Errorf("the monitor %#x of the window %#x is not among the monitors", monitor, window)
}

// refreshRate is the refresh rate (Hz) of the current mode of the monitor that holds the most of window, or nil when the window is on no
// monitor or the mode names the default rate of the hardware, which the values 0 and 1 mean.
func refreshRate(window uintptr) (*int, error) {
	// default: MonitorFromWindow with MONITOR_DEFAULTTONULL answers 0 for a window on no monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNull)
	if monitor == 0 {
		return nil, nil
	}
	info := monitorInfoEx{monitorInfo: monitorInfo{size: uint32(unsafe.Sizeof(monitorInfoEx{}))}}
	if read, _, err := procGetMonitorInfoExW.Call(monitor, uintptr(unsafe.Pointer(&info))); read == 0 {
		return nil, fmt.Errorf("monitor %#x: %w", monitor, err)
	}
	// DEVMODEW holds dmDisplayFrequency at byte 184 of its 220 bytes; dmSize at byte 68 states the size of the structure.
	var mode [220]byte
	*(*uint16)(unsafe.Pointer(&mode[68])) = uint16(len(mode))
	if read, _, err := procEnumDisplaySettingsW.Call(uintptr(unsafe.Pointer(&info.device[0])), enumCurrentSettings, uintptr(unsafe.Pointer(&mode[0]))); read == 0 {
		return nil, fmt.Errorf("display mode of %s: %w", sys.UTF16ToString(info.device[:]), err)
	}
	rate := int(*(*uint32)(unsafe.Pointer(&mode[184])))
	if rate <= 1 {
		return nil, nil
	}
	return &rate, nil
}

// guiThreadInfo is a GUITHREADINFO of the system.
type guiThreadInfo struct {
	size                                               uint32
	flags                                              uint32
	active, focus, capture, menuOwner, moveSize, caret uintptr
	caretRect                                          rect
}

// focusIn returns the window that holds the keyboard focus inside window, or 0 when the focus is outside it. The focus of the
// foreground thread may belong to another process, as to the browser process of a WebView2; the focus of the UI thread holds the focus
// of a window of this process that is not in the foreground.
func focusIn(window uintptr) uintptr {
	info := guiThreadInfo{size: uint32(unsafe.Sizeof(guiThreadInfo{}))}
	candidates := []uintptr{}
	// default: GetGUIThreadInfo of the foreground thread fails while no thread is in the foreground, which leaves the focus of the UI
	// thread to read.
	if read, _, _ := procGetGUIThreadInfo.Call(0, uintptr(unsafe.Pointer(&info))); read != 0 {
		candidates = append(candidates, info.focus)
	}
	// default: GetFocus answers 0 when the UI thread holds no focus and sets no error.
	own, _, _ := procGetFocus.Call()
	candidates = append(candidates, own)
	for _, focus := range candidates {
		if focus == 0 {
			continue
		}
		// default: GetAncestor of a window answers its root, and its error holds nothing.
		if root, _, _ := procGetAncestor.Call(focus, gaRoot); root == window {
			return focus
		}
	}
	return 0
}

// className is the class name of window.
func className(window uintptr) (string, error) {
	var name [256]uint16
	if length, _, err := procGetClassNameW.Call(window, uintptr(unsafe.Pointer(&name[0])), uintptr(len(name))); length == 0 {
		return "", fmt.Errorf("window %#x class: %w", window, err)
	}
	return sys.UTF16ToString(name[:]), nil
}

// browserProcess is the browser process of the web view, which owns the windows that draw its page.
func (v *nativeWebview) browserProcess() (uint32, error) {
	var process uint32
	if result := comCall(v.core, webviewGetBrowserPid, uintptr(unsafe.Pointer(&process))); failedResult(result) {
		return 0, resultError("get_BrowserProcessId", result)
	}
	return process, nil
}

// webviewFacts are the facts of the main web view of a window: its frame in the client area of the window in points, whether it is
// hidden and holds the focus, and the alpha of its default background. The web view is the main web view of its window, so main is
// true.
func (v *nativeWebview) facts(window uintptr, scale float64, focus uintptr) (map[string]any, error) {
	frame, err := v.bounds()
	if err != nil {
		return nil, err
	}
	var visible int32
	if result := comCall(v.controller, controllerGetIsVisible, uintptr(unsafe.Pointer(&visible))); failedResult(result) {
		return nil, resultError("get_IsVisible", result)
	}
	controller, err := queryInterface(v.controller, &iidController2, "ICoreWebView2Controller2")
	if err != nil {
		return nil, err
	}
	defer comCall(controller, slotRelease)
	// COREWEBVIEW2_COLOR is four bytes A, R, G and B.
	var color [4]uint8
	if result := comCall(controller, controller2GetDefaultBackgroundColor, uintptr(unsafe.Pointer(&color))); failedResult(result) {
		return nil, resultError("get_DefaultBackgroundColor", result)
	}
	browser, err := v.browserProcess()
	if err != nil {
		return nil, err
	}
	focused := focus != 0 && windowProcess(focus) == browser
	return map[string]any{
		"view": uint64(uintptr(v.controllerPointer)), "x": float64(frame.left) / scale, "y": float64(frame.top) / scale,
		"width": float64(frame.right-frame.left) / scale, "height": float64(frame.bottom-frame.top) / scale,
		"hidden": visible == 0, "focused": focused, "draws": color[0] != 0, "alpha": float64(color[0]) / 255, "main": true, "document": false,
	}, nil
}

// ownedWindows counts the shown top-level windows that window owns, its child OS windows.
func ownedWindows(window uintptr) (int, error) {
	count := 0
	err := eachTopLevelWindow(func(each uintptr) {
		// default: GetWindow answers 0 for a window without an owner and sets no error that matters here.
		owner, _, _ := procGetWindow.Call(each, gwOwner)
		// default: IsWindowVisible sets no error that GetLastError reads, so its value is the whole answer.
		visible, _, _ := procIsWindowVisible.Call(each)
		if owner == window && visible != 0 {
			count++
		}
	})
	return count, err
}

// topLevelWindows collects the windows of an enumeration of eachTopLevelWindow, which EnumWindows runs on the calling thread.
var topLevelWindows struct {
	sync.Mutex
	found []uintptr
}

var addTopLevelWindow = syscall.NewCallback(func(window, _ uintptr) uintptr {
	topLevelWindows.found = append(topLevelWindows.found, window)
	return 1
})

// eachTopLevelWindow calls visit with each top-level window, from the front to the back.
func eachTopLevelWindow(visit func(window uintptr)) error {
	topLevelWindows.Lock()
	topLevelWindows.found = nil
	listed, _, err := procEnumWindows.Call(addTopLevelWindow, 0)
	found := topLevelWindows.found
	topLevelWindows.Unlock()
	if listed == 0 {
		return fmt.Errorf("window enumeration: %w", err)
	}
	for _, window := range found {
		visit(window)
	}
	return nil
}

// topmost reports whether window stands at the topmost level of windows.
func topmost(window uintptr) bool {
	// default: GetWindowLongPtrW answers the style, 0 for a window that is gone, and the order skips such a window.
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle)
	return style&wsExTopmost != 0
}

// windowOrder is the place of window among the windows on the screen at its level, topmost or not, of every process: index is the
// number of such windows in front of it, count the number of such windows, and otherInFront whether a window of another process in
// front of it covers a part of its frame. A window that is not on the screen has no place, and the result is nil.
func windowOrder(window uintptr) (map[string]any, error) {
	shown, err := onScreen(window)
	if err != nil || !shown {
		return nil, err
	}
	frame, err := windowRect(window)
	if err != nil {
		return nil, err
	}
	level, process := topmost(window), windowProcess(window)
	index, count, otherInFront, behind := 0, 0, false, false
	var failure error
	err = eachTopLevelWindow(func(each uintptr) {
		if each == window {
			behind = true
			count++
			return
		}
		if topmost(each) != level {
			return
		}
		shown, err := onScreen(each)
		if err != nil {
			// A window that closed during the order is no window on the screen.
			if windowExists(each) {
				failure = err
			}
			return
		}
		if !shown {
			return
		}
		count++
		if behind {
			return
		}
		index++
		if windowProcess(each) == process {
			return
		}
		other, err := windowRect(each)
		if err != nil {
			// A window that closed during the order is no window on the screen.
			if windowExists(each) {
				failure = err
			}
			return
		}
		var common rect
		// default: IntersectRect answers 0 for frames that do not meet and sets no error.
		if met, _, _ := procIntersectRect.Call(uintptr(unsafe.Pointer(&common)), uintptr(unsafe.Pointer(&frame)), uintptr(unsafe.Pointer(&other))); met != 0 {
			otherInFront = true
		}
	})
	if err == nil {
		err = failure
	}
	if err != nil {
		return nil, err
	}
	return map[string]any{"index": index, "count": count, "otherInFront": otherInFront}, nil
}

// windowFactsRead holds the facts that WindowFactsBegin read on the UI thread, which WindowFactsFinish completes with the order.
type windowFactsRead struct {
	window uintptr
	facts  map[string]any
}

// WindowFactsBegin reads the facts of the window but its order on the UI thread, in the form of sp_window_facts
// (packages/native/include/window_facts.h): the frame of the window and the pointer in the screen coordinates of Windows (pixels), the
// client area in points, the scale of the window, its refresh rate, its states, the window that holds the focus inside it and the main
// web view. Windows attaches no sheet to a window, sets no cursor for a virtual key window and keeps no counter of activation
// notifications, so sheet and cursor are null and the activation observation is not registered; pageProcess is the renderer process of
// the main frame of the main web view, 0 before one runs it and in a window without a main web view. Call it on the UI thread.
func (implementation) WindowFactsBegin(window platform.Window) (platform.WindowFactsRead, error) {
	facts, err := windowFactsBegin(uintptr(window))
	if err != nil {
		return platform.WindowFactsRead{}, fmt.Errorf("window state: %w", err)
	}
	return platform.WindowFactsRead{Read: unsafe.Pointer(&windowFactsRead{window: uintptr(window), facts: facts}), Order: int64(window)}, nil
}

// nameOfDesktop is the name of desktop, a desktop of the window station of the process (GetUserObjectInformationW with UOI_NAME).
func nameOfDesktop(desktop uintptr) desktopName {
	var name [256]uint16
	if read, _, err := procGetUserObjectInfoW.Call(desktop, uoiName, uintptr(unsafe.Pointer(&name[0])), unsafe.Sizeof(name), 0); read == 0 {
		return desktopName{err: fmt.Errorf("GetUserObjectInformationW: %w", err)}
	}
	return desktopName{name: sys.UTF16ToString(name[:])}
}

// windowDesktop is the desktop that holds window: the desktop of its thread, which the system gives the thread with its first window.
// The handle of GetThreadDesktop belongs to the thread, so no caller closes it.
func windowDesktop(window uintptr) desktopName {
	// silent: GetWindowThreadProcessId answers the thread of a window and 0 for a window that is gone, which GetThreadDesktop refuses.
	thread, _ := sys.GetWindowThreadProcessId(sys.HWND(window), nil)
	desktop, _, err := procGetThreadDesktop.Call(uintptr(thread))
	if desktop == 0 {
		return desktopName{err: fmt.Errorf("GetThreadDesktop: %w", err)}
	}
	return nameOfDesktop(desktop)
}

// inputDesktop is the desktop that takes the input of the session: Default while the person works, the desktop of a screen saver while
// it runs. OpenInputDesktop refuses the user the desktop Winlogon, which holds the lock screen and the secure desktop of a UAC prompt.
func inputDesktop() desktopName {
	desktop, _, err := procOpenInputDesktop.Call(0, 0, desktopReadObjects)
	if desktop == 0 {
		return desktopName{err: fmt.Errorf("OpenInputDesktop: %w", err)}
	}
	read := nameOfDesktop(desktop)
	if closed, _, err := procCloseDesktop.Call(desktop); closed == 0 && read.err == nil {
		return desktopName{err: fmt.Errorf("CloseDesktop: %w", err)}
	}
	return read
}

// pointerFacts is the pointer of the facts of window: its position on the screen, or what refused it.
func pointerFacts(window uintptr) (map[string]any, error) {
	var pointer [2]int32
	if read, _, err := procGetCursorPos.Call(uintptr(unsafe.Pointer(&pointer))); read == 0 {
		return refusedPointer(err, windowDesktop(window), inputDesktop())
	}
	return map[string]any{"x": pointer[0], "y": pointer[1]}, nil
}

// desktopName is the name of a desktop or the failure of its read.
type desktopName struct {
	name string
	err  error
}

// refusedPointer is the pointer of the facts after GetCursorPos refused the position with failure, from own, the desktop of the
// window, and input, the input desktop. A screen saver, the lock screen and a secure desktop take the input on desktops of their own,
// and while they do Windows gives the threads of own no pointer position, so the pointer is unknown and names the input desktop; a
// refusal while own takes the input is an error.
func refusedPointer(failure error, own, input desktopName) (map[string]any, error) {
	if own.err != nil {
		return nil, fmt.Errorf("pointer: %w; the desktop of the window: %w", failure, own.err)
	}
	switch {
	case input.err != nil:
		return map[string]any{"unknown": fmt.Sprintf("the input desktop is one that this user cannot open (%v), not %q, the desktop of the window",
			input.err, own.name)}, nil
	case input.name != own.name:
		return map[string]any{"unknown": fmt.Sprintf("the input desktop is %q, not %q, the desktop of the window", input.name, own.name)}, nil
	}
	return nil, fmt.Errorf("pointer: %w", failure)
}

func windowFactsBegin(window uintptr) (map[string]any, error) {
	if !windowExists(window) {
		return nil, fmt.Errorf("the window %#x is gone", window)
	}
	frame, err := windowRect(window)
	if err != nil {
		return nil, err
	}
	scale, err := windowScale(window)
	if err != nil {
		return nil, err
	}
	width, height, err := contentSize(window)
	if err != nil {
		return nil, err
	}
	shown, err := onScreen(window)
	if err != nil {
		return nil, err
	}
	display, err := displayIndex(window)
	if err != nil {
		return nil, err
	}
	rate, err := refreshRate(window)
	if err != nil {
		return nil, err
	}
	children, err := ownedWindows(window)
	if err != nil {
		return nil, err
	}
	pointer, err := pointerFacts(window)
	if err != nil {
		return nil, err
	}
	// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
	zoomed, _, _ := procIsZoomed.Call(window)
	foreground := uintptr(sys.GetForegroundWindow())
	focus := focusIn(window)
	// A Windows window holds no native surface host, so no surface holds its focus.
	responder := map[string]any{"class": "", "webview": uint64(0), "surface": uint64(0), "main": false, "reference": false}
	if focus != 0 {
		class, err := className(focus)
		if err != nil {
			return nil, err
		}
		responder["class"] = class
	}
	controls := []any{}
	if windowStyle(window)&wsCaption != 0 {
		buttons, err := windowControls(window)
		if err != nil {
			return nil, err
		}
		controls = append(controls, map[string]any{"x": buttons.X, "y": buttons.Y, "width": buttons.W, "height": buttons.H, "hidden": false})
	}
	webviews := []any{}
	main := uint64(0)
	pageProcess := uint32(0)
	if view, err := mainWebviewOf(platform.Window(window)); err == nil {
		pageProcess = view.currentPageProcess()
		facts, err := view.facts(window, scale, focus)
		if err != nil {
			return nil, err
		}
		webviews = append(webviews, facts)
		main = uint64(uintptr(view.controllerPointer))
		if facts["focused"] == true {
			responder["webview"], responder["main"] = main, true
		}
	}
	surfaces, err := surfaceFacts(window, scale)
	if err != nil {
		return nil, err
	}
	return map[string]any{
		"activationObservation": map[string]any{"registered": false, "count": "0"},
		"responder":             responder,
		"main":                  main,
		"frame":                 map[string]any{"x": frame.left, "y": frame.top, "width": frame.right - frame.left, "height": frame.bottom - frame.top},
		"pointer":               pointer,
		"content":               map[string]any{"width": width, "height": height},
		"scale":                 scale,
		"refreshRate":           rate,
		"zoomed":                zoomed != 0,
		"key":                   foreground == window,
		"virtualKey":            false,
		"cursor":                nil,
		"active":                foreground != 0 && windowProcess(foreground) == sys.GetCurrentProcessId(),
		"occluded":              !shown,
		"display":               display,
		"children":              children,
		"sheet":                 nil,
		"pageProcess":           pageProcess,
		"pagelessProcesses":     nil,
		"controls":              controls,
		"webviews":              webviews,
		"nativeSurfaces":        surfaces,
		"appDomWebviews":        len(webviews),
		"documentWebviews":      0,
	}, nil
}

// WindowFactsFinish adds the order of the window among the windows on the screen to the facts that WindowFactsBegin read and returns
// them as JSON. EnumWindows reads the order on the calling thread.
func (implementation) WindowFactsFinish(read platform.WindowFactsRead) (string, error) {
	begun := (*windowFactsRead)(read.Read)
	if begun == nil {
		return "", fmt.Errorf("window state: there is no read of the window facts to finish")
	}
	order, err := windowOrder(begun.window)
	if err != nil {
		return "", fmt.Errorf("window state: %w", err)
	}
	begun.facts["order"] = order
	text, err := json.Marshal(begun.facts)
	if err != nil {
		return "", fmt.Errorf("window state: %w", err)
	}
	return string(text), nil
}

// occlusion is the occlusion observation of one window: its change and its end, the state that it reported last, and its WinEvent
// hooks.
type occlusion struct {
	changed  func(onScreen bool)
	ended    func()
	onScreen bool
	hooks    []uintptr
}

// occlusions holds the occlusion observations of the windows of the UI thread, by window. Only the UI thread reads and changes it.
var occlusions = map[uintptr]*occlusion{}

// The WinEvents of this process that change whether a window is on the screen: its destruction, its show and its hide, the start and
// the end of its minimize, and its cloak and the end of its cloak.
const (
	eventObjectDestroy   = 0x8001
	eventObjectHide      = 0x8003
	eventObjectCloaked   = 0x8017
	eventObjectUncloaked = 0x8018
)

// occlusionEvents are the events of this process that change whether a window is on the screen, as ranges of WinEvents: the
// destruction, the show and the hide of a window, the start and the end of its minimize, and its cloak and the end of its cloak.
var occlusionEvents = [][2]uintptr{
	{eventObjectDestroy, eventObjectHide}, {eventSystemMinimizeStart, eventSystemMinimizeEnd}, {eventObjectCloaked, eventObjectUncloaked},
}

// ObserveWindowOcclusion calls changed on the UI thread with whether window is on the screen (onScreen) each time that state changes.
// Out-of-context WinEvent hooks of this process, which the message loop of the UI thread delivers, judge the state again at each show,
// hide, minimize and cloak of the window. The observation ends when the window is destroyed or a later observation of the window replaces
// it, and ended then runs once on the UI thread, after which changed runs no more. Windows reports no cover of a window by other windows,
// so a cover changes nothing. A framework adapter observes each window whose framework reports no change of its occlusion on Windows.
// Call it on the UI thread.
func ObserveWindowOcclusion(window platform.Window, changed func(onScreen bool), ended func()) error {
	native := uintptr(window)
	shown, err := onScreen(native)
	if err != nil {
		return fmt.Errorf("window occlusion: %w", err)
	}
	observed := &occlusion{changed: changed, ended: ended, onScreen: shown}
	for _, events := range occlusionEvents {
		hook, _, err := procSetWinEventHook.Call(events[0], events[1], 0, occlusionEvent, uintptr(sys.GetCurrentProcessId()), 0,
			winEventOutOfContext)
		if hook == 0 {
			unhookOcclusion(observed)
			return fmt.Errorf("window occlusion: SetWinEventHook(%#x..%#x): %w", events[0], events[1], err)
		}
		observed.hooks = append(observed.hooks, hook)
	}
	replaced := occlusions[native]
	occlusions[native] = observed
	if replaced != nil {
		unhookOcclusion(replaced)
		replaced.ended()
	}
	return nil
}

// unhookOcclusion removes the WinEvent hooks of an occlusion observation.
func unhookOcclusion(observed *occlusion) {
	for _, hook := range observed.hooks {
		// default: UnhookWinEvent of a hook that the observation installed fails only for a hook that is gone, which calls nothing more.
		procUnhookWinEvent.Call(hook)
	}
}

// occlusionEvent judges the window of a WinEvent of an occlusion observation again. An event of a part of a window, such as its caret or
// its scroll bar, changes nothing of the window.
var occlusionEvent = syscall.NewCallback(func(_, event, window, object, child, _, _ uintptr) uintptr {
	if window != 0 && int32(object) == objectWindow && int32(child) == childSelf {
		occlusionChanged(event, window)
	}
	return 0
})

// occlusionChanged calls the change of the observation of window when its state changed; the destruction of the window ends its
// observation. The hooks run out of context, so an event of a window can arrive after the window is gone: the end of a window ends its
// observation as its destruction does, and is no failure. A state that cannot be read is written to standard error, as the other
// failures of the events of a window are.
func occlusionChanged(event, window uintptr) {
	observed := occlusions[window]
	if observed == nil {
		return
	}
	if event == eventObjectDestroy || !windowExists(window) {
		delete(occlusions, window)
		unhookOcclusion(observed)
		observed.ended()
		return
	}
	shown, err := onScreen(window)
	if err != nil {
		fmt.Fprintf(os.Stderr, "window occlusion: window %#x: %v\n", window, err)
		return
	}
	if shown == observed.onScreen {
		return
	}
	observed.onScreen = shown
	observed.changed(shown)
}

// The hit test.

var procPtInRegion = gdi32.NewProc("PtInRegion")

// point is a POINT of the system.
type point struct{ x, y int32 }

// windowHolds tells whether window is shown and holds the screen point inside its window region.
func windowHolds(window uintptr, at point) bool {
	// default: a style that cannot be read is 0, a hidden window, which holds no point.
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlStyle)
	if style&wsVisibleStyle == 0 {
		return false
	}
	var frame rect
	// default: a window whose frame cannot be read holds no point.
	if read, _, _ := procGetWindowRect.Call(window, uintptr(unsafe.Pointer(&frame))); read == 0 ||
		at.x < frame.left || at.y < frame.top || at.x >= frame.right || at.y >= frame.bottom {
		return false
	}
	// default: the failure of CreateRectRgn is its 0 result, handled below.
	region, _, _ := procCreateRectRgn.Call(0, 0, 0, 0)
	if region == 0 {
		// default: a region that cannot be made leaves the window rectangle, which holds the point.
		return true
	}
	// default: DeleteObject of the region that this function made frees it, and its result names only whether it was one.
	defer procDeleteObject.Call(region)
	// GetWindowRgn answers ERROR (0) for a window without a window region, whose whole rectangle shows; a region is in the
	// coordinates of the window rectangle. default: GetWindowRgn reports its failure in its result.
	if kind, _, _ := procGetWindowRgn.Call(window, region); kind == 0 {
		return true
	}
	// default: PtInRegion answers only whether the region holds the point.
	inside, _, _ := procPtInRegion.Call(region, uintptr(at.x-frame.left), uintptr(at.y-frame.top))
	return inside != 0
}

// deepestWindowAt returns the deepest shown child window of parent that holds the screen point, trying the child windows from the top
// of their order; the native view of a window passes the point through where none of its child windows holds it.
func deepestWindowAt(parent uintptr, at point) uintptr {
	for child := relatedWindow(parent, gwChild); child != 0; child = relatedWindow(child, gwHwndNext) {
		if !windowHolds(child, at) {
			continue
		}
		if found := deepestWindowAt(child, at); found != 0 {
			return found
		}
		// default: GetAncestor of a window that exists answers its root; 0 names no native view.
		root, _, _ := procGetAncestor.Call(child, gaRoot)
		nativeViews.Lock()
		view := knownNativeView(root)
		nativeViews.Unlock()
		if view != child {
			return child
		}
	}
	return 0
}

// windowText returns the window text of window, empty for a window without text.
func windowText(window uintptr) string {
	text := make([]uint16, 256)
	// default: GetWindowTextW answers 0 for a window without text, which is the empty identifier.
	length, _, _ := procGetWindowTextW.Call(window, uintptr(unsafe.Pointer(&text[0])), uintptr(len(text)))
	return sys.UTF16ToString(text[:length])
}

// WindowHit answers the hit of the point (x, y) in points of the client area of window as {view, main, identifier, hit}: hit is the
// class and the frame of the deepest shown child window that holds the point, or of window itself where none does; view is the
// document region whose window is the hit window or one of its parent windows, 0 for none; main is whether the point is on the
// workbench: it hits window itself in a window without a main web view, where the framework draws the workbench, and the main web view
// holds it in a window with one (mainWebviewHolds) (docs/spec/native-surfaces.md#document-regions-on-windows). Call it on the UI
// thread.
func (implementation) WindowHit(window platform.Window, x, y float64) (string, error) {
	top := uintptr(window)
	// default: IsWindow answers only the flag, refused below when false.
	if valid, _, _ := procIsWindow.Call(top); valid == 0 {
		return "", fmt.Errorf("window hit testing: %#x names no window", top)
	}
	if math.IsNaN(x) || math.IsInf(x, 0) || math.IsNaN(y) || math.IsInf(y, 0) {
		return "", fmt.Errorf("window hit testing: the point (%v, %v) is not finite", x, y)
	}
	// default: GetDpiForWindow answers 0 for an invalid window and sets no error; 0 is refused below.
	dpi, _, _ := procGetDpiForWindow.Call(top)
	if dpi == 0 {
		return "", fmt.Errorf("window hit testing: the window %#x has no DPI", top)
	}
	scale := float64(dpi) / 96
	var origin point
	if converted, _, err := procClientToScreen.Call(top, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		return "", fmt.Errorf("window hit testing: the client area of %#x has no place on the screen: %w", top, err)
	}
	at := point{x: origin.x + int32(math.Floor(x*scale)), y: origin.y + int32(math.Floor(y*scale))}
	leaf := deepestWindowAt(top, at)
	if leaf == 0 {
		leaf = top
	}
	var frame rect
	if leaf == top {
		if read, _, err := procGetClientRect.Call(top, uintptr(unsafe.Pointer(&frame))); read == 0 {
			return "", fmt.Errorf("window hit testing: client area of %#x: %w", top, err)
		}
	} else {
		if read, _, err := procGetWindowRect.Call(leaf, uintptr(unsafe.Pointer(&frame))); read == 0 {
			return "", fmt.Errorf("window hit testing: frame of %#x: %w", leaf, err)
		}
		frame = rect{left: frame.left - origin.x, top: frame.top - origin.y, right: frame.right - origin.x, bottom: frame.bottom - origin.y}
	}
	class := make([]uint16, 256)
	length, _, err := procGetClassNameW.Call(leaf, uintptr(unsafe.Pointer(&class[0])), uintptr(len(class)))
	if length == 0 {
		return "", fmt.Errorf("window hit testing: window %#x class: %w", leaf, err)
	}
	// The chain of the hit is the leaf and its parent windows up to window; the first of them that is a document region is the view.
	var view uintptr
	var chain []uintptr
	for current := leaf; current != 0; {
		chain = append(chain, current)
		if _, err := regionOf(current, "window hit testing"); err == nil && view == 0 {
			view = current
		}
		if current == top {
			break
		}
		// default: GetParent answers 0 for a top-level window, which ends the walk; its error does not change the chain.
		parent, _, _ := procGetParent.Call(current)
		current = parent
	}
	main := leaf == top
	if webview, err := mainWebviewOf(window); err == nil {
		main = webview.holds(at, chain)
	}
	text, err := json.Marshal(map[string]any{
		"view":       uint64(view),
		"main":       main,
		"identifier": windowText(leaf),
		"hit": map[string]any{"class": sys.UTF16ToString(class[:length]), "frame": map[string]float64{
			"x": float64(frame.left) / scale, "y": float64(frame.top) / scale,
			"width": float64(frame.right-frame.left) / scale, "height": float64(frame.bottom-frame.top) / scale,
		}},
	})
	if err != nil {
		return "", err
	}
	return string(text), nil
}

// mainWebviewHolds tells whether a main web view holds a point whose hit has chain, the hit window and its parent windows: its
// controller is visible, at, the point in the client area of parent, the parent window of the controller, lies in its bounds, the chain
// holds parent, and no window of the chain below parent is a window of the host, whose classes start with soksak-, such as the native
// view, a surface host, a document region or the window buttons. WebView2 names no window of its content, so the bounds and the parent
// window are what the host reads (docs/spec/native-surfaces.md#document-regions-on-windows).
func mainWebviewHolds(visible bool, bounds rect, at point, parent uintptr, chain []uintptr, classOf func(uintptr) string) bool {
	if !visible || at.x < bounds.left || at.x >= bounds.right || at.y < bounds.top || at.y >= bounds.bottom {
		return false
	}
	for _, window := range chain {
		if window == parent {
			return true
		}
		if strings.HasPrefix(classOf(window), "soksak-") {
			return false
		}
	}
	return false
}

// holds tells whether the main web view v holds the point at on the screen whose hit has chain (mainWebviewHolds). A web view without
// a controller, or whose controller answers none of its facts, holds no point.
func (v *nativeWebview) holds(at point, chain []uintptr) bool {
	if v.controller == 0 {
		return false
	}
	var parent uintptr
	var visible int32
	if result := comCall(v.controller, controllerGetParentWin, uintptr(unsafe.Pointer(&parent))); failedResult(result) {
		return false
	}
	if result := comCall(v.controller, controllerGetIsVisible, uintptr(unsafe.Pointer(&visible))); failedResult(result) {
		return false
	}
	bounds, err := v.bounds()
	if err != nil {
		return false
	}
	local := at
	if converted, _, _ := procScreenToClient.Call(parent, uintptr(unsafe.Pointer(&local))); converted == 0 {
		return false
	}
	return mainWebviewHolds(visible != 0, bounds, local, parent, chain, classOfWindow)
}

var procGetWindowTextW = user32.NewProc("GetWindowTextW")

// classOfWindow returns the class name of window, empty when it cannot be read.
func classOfWindow(window uintptr) string {
	class := make([]uint16, 256)
	// default: GetClassNameW answers 0 for a window whose class cannot be read, which is the empty name.
	length, _, _ := procGetClassNameW.Call(window, uintptr(unsafe.Pointer(&class[0])), uintptr(len(class)))
	return sys.UTF16ToString(class[:length])
}
