//go:build windows

package windows

import (
	"math"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

const wsPopup = 0x80000000

// popupWindow is a test window without a caption at the frame, in pixels, that the test gives.
func popupWindow(t *testing.T, frame rect) uintptr {
	t.Helper()
	window := testWindow(t)
	procSetWindowLongPtrW.Call(window, gwlStyle, wsPopup)
	if moved, _, err := procSetWindowPos.Call(window, 0, uintptr(frame.left), uintptr(frame.top), uintptr(frame.right-frame.left),
		uintptr(frame.bottom-frame.top), swpNoZOrder|swpNoActivate|swpFrameChanged); moved == 0 {
		t.Fatalf("the test window was not placed: %v", err)
	}
	return window
}

// hitTestPoint is the lParam of a hit test at the screen point (x, y).
func hitTestPoint(x, y int32) uintptr {
	return uintptr(uint16(int16(x))) | uintptr(uint16(int16(y)))<<16
}

// contract: platform.windows.titlebar.page-sets-the-height
func TestTheTitlebarRefusesAHeightOutsideItsRange(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	for _, height := range []float64{31, 201, math.NaN(), math.Inf(1)} {
		err := (implementation{}).SetTitlebarHeight(platform.Window(window), height)
		if err == nil || err.Error() != "title bar height must be a finite number from 32 through 200 points" {
			t.Fatalf("height %v: error %v", height, err)
		}
	}
}

// contract: platform.windows.titlebar.page-sets-the-height
func TestTheFirstRowOfThePageCoversTheTitlebar(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	before, err := (implementation{}).TitlebarHeight(platform.Window(window))
	if err != nil || before <= 0 {
		t.Fatalf("the caption of the system: %v, %v", before, err)
	}
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 48); err != nil {
		t.Fatal(err)
	}
	if height, err := (implementation{}).TitlebarHeight(platform.Window(window)); err != nil || height != 48 {
		t.Fatalf("title bar %v, %v, want 48", height, err)
	}
	frame, err := windowRect(window)
	if err != nil {
		t.Fatal(err)
	}
	var client rect
	procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
	if client.right != frame.right-frame.left || client.bottom != frame.bottom-frame.top {
		t.Fatalf("client %+v, want the whole window %+v", client, frame)
	}
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	row := int32(math.Round(48 * scale))
	middle := (frame.left + frame.right) / 2
	border := frameThickness(window)
	for _, hit := range []struct {
		x, y int32
		want uintptr
	}{
		{middle, frame.top + row/2, htCaption},
		{middle, frame.top + row + 4, htClient},
		{frame.left, frame.top + row + 4, htLeft},
		{frame.right - 1, frame.bottom - 1, htBottomRight},
		{middle, frame.top + border/2, htTop},
	} {
		// The hit test of a point that no caption button holds; DwmDefWindowProc answers the points of the buttons.
		if got, _, _ := procSendMessageW.Call(window, wmNcHitTest, 0, hitTestPoint(hit.x, hit.y)); got != hit.want {
			t.Errorf("hit test at %d, %d: %d, want %d", hit.x, hit.y, got, hit.want)
		}
	}
}

// contract: platform.windows.titlebar.controls-are-the-system-buttons
func TestTheControlsAreTheCaptionButtonsOfTheSystem(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	controls, err := (implementation{}).WindowControls(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	width, _, err := contentSize(window)
	if err != nil {
		t.Fatal(err)
	}
	if controls.W <= 0 || controls.H <= 0 || controls.X+controls.W > width+1 || controls.X < width/2 {
		t.Fatalf("controls %+v in a window %v wide, want the buttons at its right end", controls, width)
	}
}

// contract: platform.windows.titlebar.full-screen-and-no-caption
func TestAWindowInFullScreenKeepsNoTitlebar(t *testing.T) {
	holdDesktop(t)
	probe := testWindow(t)
	// default: MonitorFromWindow with MONITOR_DEFAULTTOPRIMARY answers a monitor for every window.
	monitor, _, _ := procMonitorFromWindow.Call(probe, monitorDefaultToPrimary)
	info := monitorInfo{size: uint32(unsafe.Sizeof(monitorInfo{}))}
	procGetMonitorInfoW.Call(monitor, uintptr(unsafe.Pointer(&info)))
	full := popupWindow(t, info.monitor)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(full), 40); err != nil {
		t.Fatal(err)
	}
	if height, err := (implementation{}).TitlebarHeight(platform.Window(full)); err != nil || height != 0 {
		t.Fatalf("title bar %v, %v of a window in full screen, want 0", height, err)
	}
	small := popupWindow(t, rect{info.monitor.left, info.monitor.top, info.monitor.left + 100, info.monitor.top + 100})
	want := "the window has no standard buttons or content view for a title bar"
	if err := (implementation{}).SetTitlebarHeight(platform.Window(small), 40); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
	if _, err := (implementation{}).TitlebarHeight(platform.Window(small)); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}

var (
	procGetWindowRgn = user32.NewProc("GetWindowRgn")
	procPtInRegion   = gdi32.NewProc("PtInRegion")
)

// contract: platform.windows.titlebar.start-page-sets-the-height
func TestTheStartPageSetsTheTitlebar(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var answers []error
	ready := func(err error) { answers = append(answers, err) }
	if err := (implementation{}).StartPageTitlebar(platform.Window(window), 1, 44, ready); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).StartPageTitlebar(platform.Window(window), 2, 10, ready); err != nil {
		t.Fatal(err)
	}
	if len(answers) != 2 || answers[0] != nil || answers[1] == nil {
		t.Fatalf("answers %v, want the set and then the refusal of 10 points", answers)
	}
	if height, err := (implementation{}).TitlebarHeight(platform.Window(window)); err != nil || height != 44 {
		t.Fatalf("title bar %v, %v, want 44", height, err)
	}
}

// coveringChild is a shown child window of window over its whole client area, as the window of a web view lies over it.
func coveringChild(t *testing.T, window uintptr) uintptr {
	t.Helper()
	var client rect
	procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
	class, _ := sys.UTF16PtrFromString("STATIC")
	child, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, 0x50000000, 0, 0, uintptr(client.right), uintptr(client.bottom), window, 0, 0, 0)
	if child == 0 {
		t.Fatalf("the test child window was not created: %v", err)
	}
	return child
}

// holds reports whether the region of child holds the screen point (x, y).
func holds(t *testing.T, child uintptr, x, y int32) bool {
	t.Helper()
	region, _, _ := procCreateRectRgn.Call(0, 0, 0, 0)
	defer procDeleteObject.Call(region)
	if kind, _, _ := procGetWindowRgn.Call(child, region); kind == 0 {
		t.Fatalf("the child window %#x has no region", child)
	}
	frame, err := windowRect(child)
	if err != nil {
		t.Fatal(err)
	}
	inside, _, _ := procPtInRegion.Call(region, uintptr(x-frame.left), uintptr(y-frame.top))
	return inside != 0
}

// contract: platform.windows.titlebar.children-leave-the-buttons-uncovered
func TestTheChildWindowsLeaveTheCaptionButtonsUncovered(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	before := coveringChild(t, window)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	// A child window that the framework adds after the set, as the window of a WebView2, leaves the buttons uncovered too.
	after := coveringChild(t, window)
	buttons, err := captionButtonsOnScreen(window)
	if err != nil {
		t.Fatal(err)
	}
	centreX, centreY := (buttons.left+buttons.right)/2, (buttons.top+buttons.bottom)/2
	for _, child := range []uintptr{before, after} {
		if holds(t, child, centreX, centreY) {
			t.Errorf("the child window %#x covers the caption buttons", child)
		}
		// The points beside the buttons in their row and at the bottom of the child stay in the child; the child keeps the size that
		// it had at its creation, so the points are taken in its own frame.
		own, err := windowRect(child)
		if err != nil {
			t.Fatal(err)
		}
		if !holds(t, child, buttons.left-4, centreY) || !holds(t, child, own.left+4, own.bottom-4) {
			t.Errorf("the child window %#x leaves out more than the caption buttons", child)
		}
	}
}
