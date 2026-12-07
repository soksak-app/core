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
		// The hit test of the window at a point that the window buttons do not hold; the window of the buttons answers their own.
		if got, _, _ := procSendMessageW.Call(window, wmNcHitTest, 0, hitTestPoint(hit.x, hit.y)); got != hit.want {
			t.Errorf("hit test at %d, %d: %d, want %d", hit.x, hit.y, got, hit.want)
		}
	}
}

// windowButtonsOf is the window of the window buttons of window, which the set of its title bar made.
func windowButtonsOf(t *testing.T, window uintptr) uintptr {
	t.Helper()
	class, _ := sys.UTF16PtrFromString(windowButtonsClass)
	// default: FindWindowExW answers 0 when window has no child window of the class, which the test reports.
	buttons, _, _ := procFindWindowExW.Call(window, 0, uintptr(unsafe.Pointer(class)), 0)
	if buttons == 0 {
		t.Fatalf("the window %#x has no window of the class %s", window, windowButtonsClass)
	}
	return buttons
}

// clientFrame is the frame of the child window child in the client pixels of window.
func clientFrame(t *testing.T, window, child uintptr) rect {
	t.Helper()
	frame, err := windowRect(child)
	if err != nil {
		t.Fatal(err)
	}
	origin := [2]int32{}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		t.Fatalf("the client origin of window %#x: %v", window, err)
	}
	return rect{frame.left - origin[0], frame.top - origin[1], frame.right - origin[0], frame.bottom - origin[1]}
}

// The window buttons fill the title bar at its right end above the other child windows, one button of 46 points for each command of
// the window, and the window controls are their room (docs/spec/hosts.md#window-buttons).
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
func TestTheWindowButtonsFillTheTitlebar(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	content := testChild(t, window, wsChild, 0, 0, 100, 100)
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	var client rect
	procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
	for _, step := range []struct {
		height  float64
		style   uintptr
		buttons int32
	}{{40, wsOverlappedWindow, 3}, {56, wsOverlappedWindow, 3}, {40, wsOverlappedWindow &^ (wsMinimizeBox | wsMaximizeBox), 1}} {
		procSetWindowLongPtrW.Call(window, gwlStyle, step.style)
		if err := (implementation{}).SetTitlebarHeight(platform.Window(window), step.height); err != nil {
			t.Fatal(err)
		}
		procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
		buttons := windowButtonsOf(t, window)
		if style, _, _ := procGetWindowLongPtrW.Call(buttons, gwlExStyle); style&wsExLayered == 0 {
			t.Fatalf("the window buttons have the extended style %#x, want a layered window", style)
		}
		if order := childrenFromTop(window); len(order) != 2 || order[0] != buttons || order[1] != content {
			t.Fatalf("the order from the top is %#x, want the buttons %#x above the content %#x", order, buttons, content)
		}
		width, height := int32(math.Round(buttonWidth*scale))*step.buttons, int32(math.Round(step.height*scale))
		if frame := clientFrame(t, window, buttons); frame != (rect{client.right - width, 0, client.right, height}) {
			t.Fatalf("a title bar of %v with %d buttons: the buttons lie at %+v, want %+v", step.height, step.buttons, frame,
				rect{client.right - width, 0, client.right, height})
		}
		controls, err := (implementation{}).WindowControls(platform.Window(window))
		if err != nil {
			t.Fatal(err)
		}
		want := platform.Rect{X: float64(client.right-width) / scale, W: float64(width) / scale, H: float64(height) / scale}
		if controls != want {
			t.Fatalf("a title bar of %v: the window controls are %+v, want the room of the buttons %+v", step.height, controls, want)
		}
	}
}

// buttonCentres are the centres of the window buttons of window in screen pixels, from the left to the right.
func buttonCentres(t *testing.T, window uintptr, count int32) [][2]int32 {
	t.Helper()
	frame, err := windowRect(windowButtonsOf(t, window))
	if err != nil {
		t.Fatal(err)
	}
	each := (frame.right - frame.left) / count
	var centres [][2]int32
	for index := range count {
		centres = append(centres, [2]int32{frame.left + index*each + each/2, (frame.top + frame.bottom) / 2})
	}
	return centres
}

// The window buttons answer the hit test of minimize, maximize and close, which brings the Snap layouts of Windows 11 over the maximize
// button and the commands of the buttons.
// contract: platform.windows.titlebar.buttons-answer-their-hit-test
func TestTheWindowButtonsAnswerTheHitTestOfTheirCommands(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	for index, want := range []uintptr{htMinButton, htMaxButton, htClose} {
		centre := buttonCentres(t, window, 3)[index]
		if got, _, _ := procSendMessageW.Call(buttons, wmNcHitTest, 0, hitTestPoint(centre[0], centre[1])); got != want {
			t.Errorf("the hit test of button %d at %v answered %d, want %d", index, centre, got, want)
		}
	}
}

// The window buttons draw their glyphs in the text colour of the scheme of the page on a backplate that keeps the alpha 1, so the
// window of the buttons takes the pointer over each of their pixels.
// contract: platform.windows.titlebar.buttons-take-the-scheme
func TestTheWindowButtonsTakeTheSchemeOfThePage(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	for _, dark := range []bool{true, false, true} {
		if err := setButtonsDark(window, dark); err != nil {
			t.Fatal(err)
		}
		pixels, width, height, err := renderButtons(window)
		if err != nil {
			t.Fatal(err)
		}
		glyph := 0
		for y := range height {
			for x := range width / 3 {
				pixel := pixels[y*width+x]
				alpha, red, green, blue := pixel>>24, pixel>>16&0xFF, pixel>>8&0xFF, pixel&0xFF
				if alpha == 0 {
					t.Fatalf("the pixel %d, %d of the buttons has the alpha 0, which takes no pointer", x, y)
				}
				// The glyphs of an inactive window, as the hidden test window is, have the alpha 0x72 where they cover a pixel.
				if alpha < 0x40 {
					continue
				}
				glyph++
				// The pixels are premultiplied: white has each channel at the alpha, black at 0.
				if dark && (red+2 < alpha || green+2 < alpha || blue+2 < alpha) || !dark && (red > 2 || green > 2 || blue > 2) {
					t.Fatalf("the glyph pixel %d, %d of the scheme dark %v is %#08x, want %s", x, y, dark, pixel,
						map[bool]string{true: "white", false: "black"}[dark])
				}
			}
		}
		if glyph == 0 {
			t.Fatalf("the minimize button of the scheme dark %v holds no glyph pixel", dark)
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

// A surface host and the dialog host of a window with window buttons stand below the buttons, and a child window that the framework
// creates after the buttons, as the window of a WebView2 that it creates again, leaves them on top.
// contract: platform.windows.titlebar.top-windows-stay-below-the-buttons
func TestTheTopWindowsOfAWindowStayBelowItsWindowButtons(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	webviewsMu.Lock()
	webviews[window].main = true
	webviewsMu.Unlock()
	content := testChild(t, window, wsChild, 0, 0, 100, 100)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	first := testSurface(t, platform.Window(window))
	if order := childrenFromTop(window); len(order) != 3 || order[0] != buttons || order[1] != first || order[2] != content {
		t.Fatalf("the order from the top is %#x, want the buttons %#x, the host %#x and the content %#x", order, buttons, first, content)
	}
	if err := (implementation{}).MarkDialogSurface(windowPointer(first)); err != nil {
		t.Fatal(err)
	}
	second := testSurface(t, platform.Window(window))
	if order := childrenFromTop(window); len(order) != 4 || order[0] != buttons || order[1] != first || order[2] != second {
		t.Fatalf("the order from the top is %#x, want the buttons %#x, the dialog host %#x and the host %#x", order, buttons, first, second)
	}
	later := testChild(t, window, wsChild, 0, 0, 100, 100)
	if order := childrenFromTop(window); len(order) != 5 || order[0] != buttons || order[1] != later {
		t.Fatalf("the order from the top is %#x, want the buttons %#x above the later child window %#x", order, buttons, later)
	}
}
