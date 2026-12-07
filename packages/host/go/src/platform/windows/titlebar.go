//go:build windows

package windows

// The title bar of a window on Windows. The page draws the first row of the window, and the platform draws the window buttons over its
// right end (window_buttons.go), as the mygo fork draws the buttons of a window with a hidden title bar (docs/spec/hosts.md#window-buttons):
// the caption buttons of the system keep the caption height of the system and lie under the drawing of the window. The platform makes
// the whole window its client area (WM_NCCALCSIZE) and extends no frame of the desktop window manager, so the desktop window manager
// draws no caption buttons, and the window keeps its caption and its sizing frame, from which the desktop window manager draws its
// shadow. It answers the hit test of the window (WM_NCHITTEST): the sizing border at the edges, and the caption in the first row, where
// no child window of the page takes the pointer, so a drag moves the window and the system menu, the double click and Snap work; the
// window of the buttons answers the hit test of the buttons.

import (
	"errors"
	"fmt"
	"math"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procGetSystemMetricsForDpi = user32.NewProc("GetSystemMetricsForDpi")
	procClientToScreen         = user32.NewProc("ClientToScreen")
	procSetWindowRgn           = user32.NewProc("SetWindowRgn")
	gdi32                      = sys.NewLazySystemDLL("gdi32.dll")
	procCreateRectRgn          = gdi32.NewProc("CreateRectRgn")
	procCombineRgn             = gdi32.NewProc("CombineRgn")
	procDeleteObject           = gdi32.NewProc("DeleteObject")
)

// The values of the title bar (winuser.h, dwmapi.h).
const (
	wmActivate               = 0x0006
	wmNcCalcSize             = 0x0083
	wmDpiChanged             = 0x02E0
	htClient                 = 1
	htCaption                = 2
	htLeft                   = 10
	htRight                  = 11
	htTop                    = 12
	htTopLeft                = 13
	htTopRight               = 14
	htBottom                 = 15
	htBottomLeft             = 16
	htBottomRight            = 17
	gwlStyle                 = ^uintptr(15) // GWL_STYLE, -16
	wsCaption                = 0x00C00000
	smCyCaption              = 4
	smCxFrame                = 32
	smCyFrame                = 33
	smCxPaddedBorder         = 92
	dwmwaCaptionButtonBounds = 5
	// titlebarSubclass is the identifier of the subclass procedure of a window with a title bar of the page.
	titlebarSubclass = 0x736f6b74
)

// errNoTitlebar is the failure of a title bar operation on a window without the caption of the system.
var errNoTitlebar = errors.New("the window has no standard buttons or content view for a title bar")

// titlebar is the title bar of a window whose title bar or window buttons the page sets.
type titlebar struct {
	// height is the title bar height (pt) that the page set, 0 while it set none.
	height float64
	// buttons is the window of the window buttons, 0 until the page sets a height.
	buttons uintptr
	// dark is the scheme of the theme of the page, and active whether the window is the active window.
	dark, active bool
	// hot is the index of the button under the pointer and pressed that of the pressed button, -1 for none; tracking tells that the
	// leave of the pointer is tracked.
	hot, pressed int
	tracking     bool
}

// titlebars holds the title bar of each window whose title bar or window buttons the page sets.
var titlebars = struct {
	sync.Mutex
	of map[uintptr]*titlebar
}{of: map[uintptr]*titlebar{}}

// titlebarOf is the title bar of window, nil for a window whose title bar the page did not touch.
func titlebarOf(window uintptr) *titlebar {
	titlebars.Lock()
	defer titlebars.Unlock()
	return titlebars.of[window]
}

// titlebarState is the title bar of window, which it records and whose subclass procedure it installs at the first call, so the
// destruction of the window forgets it. Call it on the UI thread.
func titlebarState(window uintptr) (*titlebar, error) {
	if !windowExists(window) {
		return nil, fmt.Errorf("the window %#x is gone", window)
	}
	if state := titlebarOf(window); state != nil {
		return state, nil
	}
	// default: GetForegroundWindow sets no error, and a window of another thread is no active window of this one.
	foreground, _, _ := procGetForegroundWindow.Call()
	state := &titlebar{hot: -1, pressed: -1, active: foreground == window}
	titlebars.Lock()
	titlebars.of[window] = state
	titlebars.Unlock()
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(window, titlebarProcedure(), titlebarSubclass, 0); done == 0 {
		titlebars.Lock()
		delete(titlebars.of, window)
		titlebars.Unlock()
		return nil, fmt.Errorf("the window %#x was not subclassed for its title bar", window)
	}
	return state, nil
}

// windowStyle is the style of window.
func windowStyle(window uintptr) uintptr {
	// default: GetWindowLongPtrW answers 0 for a window that is gone, which has no caption, and the caller checks that the window exists.
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlStyle)
	return style
}

// fullScreen reports whether window shows in full screen: it has no caption and covers its monitor, as a framework puts a window in
// full screen on Windows.
func fullScreen(window uintptr) (bool, error) {
	if windowStyle(window)&wsCaption != 0 {
		return false, nil
	}
	// default: MonitorFromWindow with MONITOR_DEFAULTTONULL answers 0 for a window on no monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(window, monitorDefaultToNull)
	if monitor == 0 {
		return false, nil
	}
	info := monitorInfo{size: uint32(unsafe.Sizeof(monitorInfo{}))}
	if read, _, err := procGetMonitorInfoW.Call(monitor, uintptr(unsafe.Pointer(&info))); read == 0 {
		return false, fmt.Errorf("monitor %#x: %w", monitor, err)
	}
	frame, err := windowRect(window)
	if err != nil {
		return false, err
	}
	return frame == info.monitor, nil
}

// systemMetric is the system metric index at the DPI of window.
func systemMetric(window, index uintptr) int32 {
	// default: GetDpiForWindow answers 0 for a window that is gone, and GetSystemMetricsForDpi answers the metric at the DPI it gets.
	dpi, _, _ := procGetDpiForWindow.Call(window)
	// default: GetSystemMetricsForDpi answers the metric, 0 for an index without one, and sets no error that matters here.
	value, _, _ := procGetSystemMetricsForDpi.Call(index, dpi)
	return int32(value)
}

// frameThickness is the width of the sizing border of window in pixels.
func frameThickness(window uintptr) int32 {
	return systemMetric(window, smCxFrame) + systemMetric(window, smCxPaddedBorder)
}

// TitlebarHeight returns the title bar height (pt) of the window: the height that the page set, the caption of the system while the page
// set none, and 0 in full screen, where the window shows no title bar. A window without a caption fails. Call it on the UI thread.
func (implementation) TitlebarHeight(window platform.Window) (float64, error) {
	return titlebarHeight(uintptr(window))
}

func titlebarHeight(window uintptr) (float64, error) {
	if !windowExists(window) {
		return 0, fmt.Errorf("the window %#x is gone", window)
	}
	full, err := fullScreen(window)
	if err != nil || full {
		return 0, err
	}
	if windowStyle(window)&wsCaption == 0 {
		return 0, errNoTitlebar
	}
	if state := titlebarOf(window); state != nil && state.height > 0 {
		return state.height, nil
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, err
	}
	return float64(systemMetric(window, smCyCaption)+systemMetric(window, smCyFrame)+systemMetric(window, smCxPaddedBorder)) / scale, nil
}

// SetTitlebarHeight sets the title bar of the window to height (pt): the first row of the page covers it and the window buttons fill
// it at its right end. A height outside 32 through 200 points and a window without a caption fail; a window in full screen shows no
// title bar, so the call succeeds without a change. Call it on the UI thread.
func (implementation) SetTitlebarHeight(window platform.Window, height float64) error {
	return setTitlebarHeight(uintptr(window), height)
}

func setTitlebarHeight(window uintptr, height float64) error {
	if math.IsNaN(height) || math.IsInf(height, 0) || height < 32 || height > 200 {
		return errors.New("title bar height must be a finite number from 32 through 200 points")
	}
	if !windowExists(window) {
		return fmt.Errorf("the window %#x is gone", window)
	}
	full, err := fullScreen(window)
	if err != nil || full {
		return err
	}
	if windowStyle(window)&wsCaption == 0 {
		return errNoTitlebar
	}
	state, err := titlebarState(window)
	if err != nil {
		return err
	}
	// The buttons come first, so a window whose buttons fail keeps the title bar and the client area that it had.
	if buttonsWindow(window) == 0 {
		buttons, err := createWindowButtons(window)
		if err != nil {
			return err
		}
		titlebars.Lock()
		state.buttons = buttons
		titlebars.Unlock()
	}
	titlebars.Lock()
	first := state.height == 0
	state.height = height
	titlebars.Unlock()
	if first {
		// The frame change makes the system ask the window for its client area again (WM_NCCALCSIZE).
		if moved, _, err := procSetWindowPos.Call(window, 0, 0, 0, 0, 0, swpNoSize|swpNoMove|swpNoZOrder|swpNoActivate|swpFrameChanged); moved == 0 {
			return fmt.Errorf("window %#x frame change: %w", window, err)
		}
	}
	return layoutButtons(window)
}

// StartPageTitlebar sets the title bar of the window to height (pt) when a new page starts and calls ready with the result of the set.
// The platform has no layout transaction to commit the title bar with the first display of the new page; the change and the window
// buttons of the new height are shown at once, so the previous page shows its row under a title bar of the new height until the new
// page draws. Call it on the UI thread.
func (implementation) StartPageTitlebar(window platform.Window, _ uint64, height float64, ready func(error)) error {
	ready(setTitlebarHeight(uintptr(window), height))
	return nil
}

// The flags of SetWindowPos that only the title bar uses.
const (
	swpNoMove       = 0x0002
	swpFrameChanged = 0x0020
)

// titlebarPixels is the title bar height of window in pixels, 0 for a window whose title bar the page does not set.
func titlebarPixels(window uintptr) (int32, error) {
	state := titlebarOf(window)
	if state == nil || state.height == 0 {
		return 0, nil
	}
	titlebars.Lock()
	height := state.height
	titlebars.Unlock()
	scale, err := windowScale(window)
	if err != nil {
		return 0, err
	}
	return int32(math.Round(height * scale)), nil
}

// titlebarHit answers the hit test of the point (x, y) in screen pixels of window: the sizing border at the edges of a window that is not
// maximized, the caption in the first row, and the client area below it.
func titlebarHit(window uintptr, x, y int32) (uintptr, error) {
	frame, err := windowRect(window)
	if err != nil {
		return 0, err
	}
	row, err := titlebarPixels(window)
	if err != nil {
		return 0, err
	}
	// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
	zoomed, _, _ := procIsZoomed.Call(window)
	border := frameThickness(window)
	if zoomed != 0 {
		border = 0
	}
	left, right := x < frame.left+border, x >= frame.right-border
	top, bottom := y < frame.top+border, y >= frame.bottom-border
	switch {
	case top && left:
		return htTopLeft, nil
	case top && right:
		return htTopRight, nil
	case bottom && left:
		return htBottomLeft, nil
	case bottom && right:
		return htBottomRight, nil
	case left:
		return htLeft, nil
	case right:
		return htRight, nil
	case top:
		return htTop, nil
	case bottom:
		return htBottom, nil
	case y < frame.top+row:
		return htCaption, nil
	}
	return htClient, nil
}

// titlebarProcedure is the subclass procedure of a window whose title bar or window buttons the page sets.
var titlebarProcedure = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		set := false
		if state := titlebarOf(window); state != nil {
			titlebars.Lock()
			set = state.height > 0
			titlebars.Unlock()
		}
		switch message {
		case wmNcCalcSize:
			if wParam == 0 || !set {
				break
			}
			var area rect
			// default: RtlMoveMemory returns nothing and sets no error; the first rectangle of NCCALCSIZE_PARAMS is the new window frame.
			procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&area)), lParam, unsafe.Sizeof(area))
			// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
			if zoomed, _, _ := procIsZoomed.Call(window); zoomed != 0 {
				// A maximized window, which the system places with its sizing border outside the monitor, keeps its client area on the
				// monitor.
				inset := frameThickness(window)
				area.left, area.top, area.right, area.bottom = area.left+inset, area.top+inset, area.right-inset, area.bottom-inset
			} else {
				// The window keeps the sizing border of the default window procedure at the left, the right and the bottom, which
				// Windows 10 and later draw invisible outside the visible frame, and the client area reaches the top of the window, so
				// the page covers the first row and the window buttons end at the visible right edge, as the mygo fork and GPUI compute
				// the client area of a window with a hidden title bar.
				top := area.top
				// default: DefWindowProcW of WM_NCCALCSIZE writes the client area into the parameters, which are read again below.
				procDefWindowProcW.Call(window, message, wParam, lParam)
				// default: as above.
				procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&area)), lParam, unsafe.Sizeof(area))
				area.top = top
			}
			// default: RtlMoveMemory returns nothing and sets no error.
			procRtlMoveMemory.Call(lParam, uintptr(unsafe.Pointer(&area)), unsafe.Sizeof(area))
			return 0
		case wmNcHitTest:
			if !set {
				break
			}
			hit, err := titlebarHit(window, int32(int16(lParam)), int32(int16(lParam>>16)))
			if err == nil {
				return hit
			}
			logError("title bar", fmt.Sprintf("window %#x: %v", window, err))
		case wmSize, wmDpiChanged, wmParentNotify:
			// A resize moves the window buttons and changes the glyph of maximize and restore, a change of the DPI changes their pixels,
			// and a new child window, such as the window of a WebView2, covers them until they rise again; the parent notice of a press
			// or a destruction of a child changes none of them.
			if message == wmParentNotify && wParam&0xFFFF != wmCreate {
				break
			}
			// default: DefSubclassProc answers the message, and its value is the whole answer.
			result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
			if err := layoutButtons(window); err != nil {
				logError("window buttons", fmt.Sprintf("window %#x: %v", window, err))
			}
			return result
		case wmActivate:
			// The buttons of an inactive window draw fainter glyphs.
			if state := titlebarOf(window); state != nil {
				titlebars.Lock()
				state.active = wParam&0xFFFF != 0
				titlebars.Unlock()
				if err := paintButtons(window); err != nil {
					logError("window buttons", fmt.Sprintf("window %#x: %v", window, err))
				}
			}
		case wmDestroy:
			titlebars.Lock()
			delete(titlebars.of, window)
			titlebars.Unlock()
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, titlebarSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// WindowControls returns the area of the window buttons in page coordinates (pt): the room of the buttons that the platform draws in a
// window whose title bar the page set, which is empty in full screen, and the caption buttons of the system, which the desktop window
// manager reports in the coordinates of the window (DWMWA_CAPTION_BUTTON_BOUNDS), before the page set it; the page reserves it in its
// first row. Call it on the UI thread.
func (implementation) WindowControls(window platform.Window) (platform.Rect, error) {
	area, err := windowControls(uintptr(window))
	if err != nil {
		return platform.Rect{}, fmt.Errorf("window controls: %w", err)
	}
	return area, nil
}

func windowControls(window uintptr) (platform.Rect, error) {
	if buttonsWindow(window) == 0 {
		return captionButtons(window)
	}
	full, err := fullScreen(window)
	if err != nil || full {
		return platform.Rect{}, err
	}
	left, width, height, err := buttonsArea(window)
	if err != nil {
		return platform.Rect{}, err
	}
	scale, err := windowScale(window)
	if err != nil {
		return platform.Rect{}, err
	}
	return platform.Rect{X: float64(left) / scale, W: float64(width) / scale, H: float64(height) / scale}, nil
}

// captionButtons is the area of the caption buttons of window in the client coordinates of window in points.
func captionButtons(window uintptr) (platform.Rect, error) {
	if !windowExists(window) {
		return platform.Rect{}, fmt.Errorf("the window %#x is gone", window)
	}
	var bounds rect
	// default: DwmGetWindowAttribute reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmGetWindowAttribute.Call(window, dwmwaCaptionButtonBounds, uintptr(unsafe.Pointer(&bounds)), unsafe.Sizeof(bounds)); failedResult(result) {
		return platform.Rect{}, resultError("DwmGetWindowAttribute(DWMWA_CAPTION_BUTTON_BOUNDS)", result)
	}
	frame, err := windowRect(window)
	if err != nil {
		return platform.Rect{}, err
	}
	// The client area starts at the screen point of its origin, which the frame and the border of the window offset from the window.
	origin := [2]int32{}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		return platform.Rect{}, fmt.Errorf("window %#x client origin: %w", window, err)
	}
	scale, err := windowScale(window)
	if err != nil {
		return platform.Rect{}, err
	}
	offsetX, offsetY := origin[0]-frame.left, origin[1]-frame.top
	return platform.Rect{
		X: float64(bounds.left-offsetX) / scale, Y: float64(bounds.top-offsetY) / scale,
		W: float64(bounds.right-bounds.left) / scale, H: float64(bounds.bottom-bounds.top) / scale,
	}, nil
}

// The values of the child windows and their regions (winuser.h, wingdi.h).
const (
	wmCreate       = 0x0001
	wmSize         = 0x0005
	wmParentNotify = 0x0210
	gwChild        = 5
	gwHwndNext     = 2
	rgnDiff        = 4
)
