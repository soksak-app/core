//go:build windows

package windows

// The title bar of a window on Windows. The page draws the first row of the window, and the caption buttons stay the buttons of the
// system, as AppKit keeps its own buttons on macOS (docs/spec/hosts.md#window-buttons): the Snap layouts of Windows 11 open on the hover
// of the maximize button of the system, which a button that the page draws does not receive. The platform extends the frame of the
// desktop window manager into the client area by the height of the title bar (DwmExtendFrameIntoClientArea), so the desktop window
// manager keeps drawing the minimize, maximize and close buttons there, and makes the whole window its client area (WM_NCCALCSIZE),
// so the page covers the first row. It answers the hit test of the window (WM_NCHITTEST): the buttons through DwmDefWindowProc, the
// sizing border at the edges, and the caption in the first row, where no child window of the page takes the pointer, so a drag moves
// the window and the system menu, the double click and Snap work. The platform draws nothing.

import (
	"errors"
	"fmt"
	"math"
	"os"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procDwmExtendFrameIntoClientArea = dwmapi.NewProc("DwmExtendFrameIntoClientArea")
	procDwmDefWindowProc             = dwmapi.NewProc("DwmDefWindowProc")
	procGetSystemMetricsForDpi       = user32.NewProc("GetSystemMetricsForDpi")
	procClientToScreen               = user32.NewProc("ClientToScreen")
	procSetWindowRgn                 = user32.NewProc("SetWindowRgn")
	gdi32                            = sys.NewLazySystemDLL("gdi32.dll")
	procCreateRectRgn                = gdi32.NewProc("CreateRectRgn")
	procCombineRgn                   = gdi32.NewProc("CombineRgn")
	procDeleteObject                 = gdi32.NewProc("DeleteObject")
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

// errNoTitlebar is the failure of a title bar operation on a window without the caption of the system, which holds the buttons.
var errNoTitlebar = errors.New("the window has no standard buttons or content view for a title bar")

// titlebars holds the title bar height (pt) of each window whose title bar the page sets.
var titlebars = struct {
	sync.Mutex
	of map[uintptr]float64
}{of: map[uintptr]float64{}}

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
	titlebars.Lock()
	height, set := titlebars.of[window]
	titlebars.Unlock()
	if set {
		return height, nil
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, err
	}
	return float64(systemMetric(window, smCyCaption)+systemMetric(window, smCyFrame)+systemMetric(window, smCxPaddedBorder)) / scale, nil
}

// SetTitlebarHeight sets the title bar of the window to height (pt): the first row of the page covers it and the desktop window manager
// draws the caption buttons of the system in it. A height outside 32 through 200 points and a window without a caption fail; a window in
// full screen shows no title bar, so the call succeeds without a change. Call it on the UI thread.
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
	titlebars.Lock()
	_, subclassed := titlebars.of[window]
	titlebars.of[window] = height
	titlebars.Unlock()
	if !subclassed {
		// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
		if done, _, _ := procSetWindowSubclass.Call(window, titlebarProcedure(), titlebarSubclass, 0); done == 0 {
			titlebars.Lock()
			delete(titlebars.of, window)
			titlebars.Unlock()
			return fmt.Errorf("the window %#x was not subclassed for its title bar", window)
		}
	}
	if err := extendFrame(window); err != nil {
		return err
	}
	// The frame change makes the system ask the window for its client area again (WM_NCCALCSIZE).
	if moved, _, err := procSetWindowPos.Call(window, 0, 0, 0, 0, 0, swpNoSize|swpNoMove|swpNoZOrder|swpNoActivate|swpFrameChanged); moved == 0 {
		return fmt.Errorf("window %#x frame change: %w", window, err)
	}
	return uncoverButtons(window)
}

// StartPageTitlebar sets the title bar of the window to height (pt) when a new page starts and calls ready with the result of the set.
// The platform has no layout transaction to commit the title bar with the first display of the new page; the change is shown at once,
// and the caption buttons, which the desktop window manager draws at the top of the row at the size of the system, keep their place, so
// the previous page shows only its row under a caption of the new height until the new page draws. Call it on the UI thread.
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
	titlebars.Lock()
	height, set := titlebars.of[window]
	titlebars.Unlock()
	if !set {
		return 0, nil
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, err
	}
	return int32(math.Round(height * scale)), nil
}

// extendFrame extends the frame of the desktop window manager into the client area of window by its title bar, where the desktop window
// manager draws the caption buttons.
func extendFrame(window uintptr) error {
	top, err := titlebarPixels(window)
	if err != nil {
		return err
	}
	margins := [4]int32{0, 0, top, 0} // MARGINS: left, right, top, bottom
	// default: DwmExtendFrameIntoClientArea reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmExtendFrameIntoClientArea.Call(window, uintptr(unsafe.Pointer(&margins))); failedResult(result) {
		return resultError("DwmExtendFrameIntoClientArea", result)
	}
	return nil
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

// titlebarProcedure is the subclass procedure of a window whose title bar the page sets.
var titlebarProcedure = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		switch message {
		case wmNcCalcSize:
			if wParam == 0 {
				break
			}
			// The whole window is the client area, so the page covers the first row; a maximized window, which the system places with
			// its sizing border outside the monitor, keeps its client area on the monitor.
			// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
			if zoomed, _, _ := procIsZoomed.Call(window); zoomed != 0 {
				inset := frameThickness(window)
				var area rect
				// default: RtlMoveMemory returns nothing and sets no error; the first rectangle of NCCALCSIZE_PARAMS is the new window frame.
				procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&area)), lParam, unsafe.Sizeof(area))
				area.left, area.top, area.right, area.bottom = area.left+inset, area.top+inset, area.right-inset, area.bottom-inset
				// default: RtlMoveMemory returns nothing and sets no error.
				procRtlMoveMemory.Call(lParam, uintptr(unsafe.Pointer(&area)), unsafe.Sizeof(area))
			}
			return 0
		case wmNcHitTest:
			var answer uintptr
			// default: DwmDefWindowProc answers whether it handled the message, and a point outside the caption buttons is not handled.
			if handled, _, _ := procDwmDefWindowProc.Call(window, message, wParam, lParam, uintptr(unsafe.Pointer(&answer))); handled != 0 {
				return answer
			}
			hit, err := titlebarHit(window, int32(int16(lParam)), int32(int16(lParam>>16)))
			if err == nil {
				return hit
			}
		case wmSize, wmParentNotify:
			// A resize moves the caption buttons, and a new child window, such as the window of a WebView2, covers them until its region
			// leaves them out; the parent notice of a press or a destruction of a child changes neither.
			if message == wmParentNotify && wParam&0xFFFF != wmCreate {
				break
			}
			// default: DefSubclassProc answers the message, and its value is the whole answer.
			result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
			if err := uncoverButtons(window); err != nil {
				fmt.Fprintf(os.Stderr, "title bar: window %#x: %v\n", window, err)
			}
			return result
		case wmActivate, wmDpiChanged:
			// The frame of the desktop window manager is extended again at each activation, as its composition asks, and at each change of
			// the DPI, which changes the title bar in pixels.
			if err := extendFrame(window); err != nil {
				fmt.Fprintf(os.Stderr, "title bar: window %#x: %v\n", window, err)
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

// WindowControls returns the area of the caption buttons of the system in page coordinates (pt), which the desktop window manager reports
// in the coordinates of the window (DWMWA_CAPTION_BUTTON_BOUNDS); the page reserves it in its first row. Call it on the UI thread.
func (implementation) WindowControls(window platform.Window) (platform.Rect, error) {
	area, err := captionButtons(uintptr(window))
	if err != nil {
		return platform.Rect{}, fmt.Errorf("window controls: %w", err)
	}
	return area, nil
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

// uncoverButtons gives each child window of window a region without the caption buttons, so a press on a button is delivered to the
// window, whose hit test answers the button through the desktop window manager, and the buttons show above the page. A child window,
// such as the window of the main web view, takes the pointer wherever it lies, and the region of a window also bounds its descendant
// windows, the windows of the browser process of a WebView2 among them.
func uncoverButtons(window uintptr) error {
	buttons, err := captionButtonsOnScreen(window)
	if err != nil {
		return err
	}
	// default: GetWindow answers 0 after the last child window and sets no error that matters here.
	child, _, _ := procGetWindow.Call(window, gwChild)
	for child != 0 {
		if err := leaveOut(child, buttons); err != nil {
			return err
		}
		// default: GetWindow answers 0 after the last child window and sets no error that matters here.
		next, _, _ := procGetWindow.Call(child, gwHwndNext)
		child = next
	}
	return nil
}

// captionButtonsOnScreen is the area of the caption buttons of window in screen pixels.
func captionButtonsOnScreen(window uintptr) (rect, error) {
	var bounds rect
	// default: DwmGetWindowAttribute reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procDwmGetWindowAttribute.Call(window, dwmwaCaptionButtonBounds, uintptr(unsafe.Pointer(&bounds)), unsafe.Sizeof(bounds)); failedResult(result) {
		return rect{}, resultError("DwmGetWindowAttribute(DWMWA_CAPTION_BUTTON_BOUNDS)", result)
	}
	frame, err := windowRect(window)
	if err != nil {
		return rect{}, err
	}
	return rect{bounds.left + frame.left, bounds.top + frame.top, bounds.right + frame.left, bounds.bottom + frame.top}, nil
}

// leaveOut sets the region of child to its whole frame without area, in screen pixels.
func leaveOut(child uintptr, area rect) error {
	frame, err := windowRect(child)
	if err != nil {
		return err
	}
	whole, _, err := procCreateRectRgn.Call(0, 0, uintptr(frame.right-frame.left), uintptr(frame.bottom-frame.top))
	if whole == 0 {
		return fmt.Errorf("region of window %#x: %w", child, err)
	}
	hole, _, err := procCreateRectRgn.Call(uintptr(area.left-frame.left), uintptr(area.top-frame.top), uintptr(area.right-frame.left), uintptr(area.bottom-frame.top))
	if hole == 0 {
		// default: DeleteObject of a region that this function made frees it, and its result names only whether it was one.
		procDeleteObject.Call(whole)
		return fmt.Errorf("region of the caption buttons: %w", err)
	}
	// default: CombineRgn answers the kind of the region, ERROR (0) only for an invalid region, which the regions above are not.
	procCombineRgn.Call(whole, whole, hole, rgnDiff)
	// default: as above.
	procDeleteObject.Call(hole)
	// The system owns the region after SetWindowRgn succeeded.
	if done, _, err := procSetWindowRgn.Call(child, whole, 1); done == 0 {
		// default: as above.
		procDeleteObject.Call(whole)
		return fmt.Errorf("region of window %#x: %w", child, err)
	}
	return nil
}
