//go:build windows

package windows

import (
	"math"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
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
	origin := [2]int32{}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		t.Fatalf("the client origin: %v", err)
	}
	// The client area reaches the top of the window and keeps the sizing border of the default window procedure at the other edges,
	// which Windows draws invisible outside the visible frame.
	side := frameThickness(window)
	bottom := systemMetric(window, smCyFrame) + systemMetric(window, smCxPaddedBorder)
	got := [4]int32{origin[0], origin[1], client.right, client.bottom}
	want := [4]int32{frame.left + side, frame.top, frame.right - frame.left - 2*side, frame.bottom - frame.top - bottom}
	if got != want {
		t.Fatalf("the client area at x, y with width, height %v, want %v, the window %+v without its sizing border at the left, the "+
			"right and the bottom", got, want, frame)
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
		// The hit test of the window at a point that the window buttons do not hold; the window of the buttons answers their own.
		if got, _, _ := procSendMessageW.Call(window, wmNcHitTest, 0, hitTestPoint(hit.x, hit.y)); got != hit.want {
			t.Errorf("hit test at %d, %d: %d, want %d", hit.x, hit.y, got, hit.want)
		}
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

var procGetWindowRgn = user32.NewProc("GetWindowRgn")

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
