//go:build windows

package windows

import (
	"math"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// registerTestWebview enters a web view of window into the registry as SetWebview does, without the COM objects that only the
// calls of the web view read, and removes it at the end of the test.
func registerTestWebview(t *testing.T, window uintptr, controller unsafe.Pointer) {
	t.Helper()
	webviewsMu.Lock()
	webviews[window] = &nativeWebview{window: window, controllerPointer: controller}
	webviewsMu.Unlock()
	t.Cleanup(func() {
		webviewsMu.Lock()
		delete(webviews, window)
		webviewsMu.Unlock()
	})
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestTheMainWebViewIsTheWebViewThatTheFrameworkSet(t *testing.T) {
	holdDesktop(t)
	var controller byte
	window := uintptr(0x7001)
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	// The registration of the same web view again changes nothing.
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	main, err := (implementation{}).MainWebview(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	if main != unsafe.Pointer(&controller) {
		t.Fatalf("main web view %p, want the controller %p", main, &controller)
	}
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestAWindowWithoutAWebViewHasNoMainWebView(t *testing.T) {
	holdDesktop(t)
	window := platform.Window(0x7002)
	want := "the main web view was not registered: the framework set no web view of the window"
	if err := (implementation{}).SetMainWebview(window); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
	if _, err := (implementation{}).MainWebview(window); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
	if err := (implementation{}).ConfigureMainWindow(window, true); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
}

// mainTestWebview registers a web view of window as its main web view and returns it.
func mainTestWebview(t *testing.T, window uintptr) *nativeWebview {
	t.Helper()
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	view, err := mainWebviewOf(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	return view
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
func TestTheRevealWaitsForTheFirstLoadOfTheMainWebView(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	view := mainTestWebview(t, window)
	if err := (implementation{}).RevealAfterLoad(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if got := windowAttribute(t, window, dwmwaCloaked); got != dwmCloakedApp {
		t.Fatalf("cloaked %d before the load, want %d", got, dwmCloakedApp)
	}
	// A second reveal while the first one waits changes nothing.
	if err := (implementation{}).RevealAfterLoad(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	view.loadEnded()
	if got := windowAttribute(t, window, dwmwaCloaked); got != 0 {
		t.Fatalf("cloaked %d after the load, want 0", got)
	}
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
func TestARevealAfterTheFirstLoadHidesNothing(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	view := mainTestWebview(t, window)
	view.loadEnded()
	if err := (implementation{}).RevealAfterLoad(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if got := windowAttribute(t, window, dwmwaCloaked); got != 0 {
		t.Fatalf("cloaked %d, want 0", got)
	}
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
func TestARevealNeedsAMainWebView(t *testing.T) {
	holdDesktop(t)
	want := "window reveal: the window has no registered main web view"
	if err := (implementation{}).RevealAfterLoad(platform.Window(0x7004)); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestAWebViewIsNoMainWebViewBeforeItsRegistration(t *testing.T) {
	holdDesktop(t)
	var controller byte
	window := uintptr(0x7003)
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if _, err := (implementation{}).MainWebview(platform.Window(window)); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
}

// procSendMessageW is declared by termination_test.go of the same package.
var (
	procSetParent = user32.NewProc("SetParent")
	procGetParent = user32.NewProc("GetParent")
)

// topLevelWindow is a hidden top-level window of the test (testWindow).
func topLevelWindow(t *testing.T) platform.Window { return platform.Window(testWindow(t)) }

func handleOf(view unsafe.Pointer) uintptr { return *(*uintptr)(unsafe.Pointer(&view)) }

// contract: platform.windows.native-view.hidden-child-of-its-window
func TestTheNativeViewIsAHiddenChildOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	if view == 0 {
		t.Fatal("the window has no native view")
	}
	if parent, _, _ := procGetParent.Call(view); parent != uintptr(window) {
		t.Fatalf("the native view %#x has the parent %#x, want the window %#x", view, parent, window)
	}
	if visible, _, _ := procIsWindowVisible.Call(view); visible != 0 {
		t.Fatal("the native view shows before the framework placed it")
	}
}

// contract: platform.windows.native-view.one-view-for-each-window
func TestTheNativeViewOfAWindowIsOneView(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	first := handleOf(implementation{}.NativeView(window))
	if again := handleOf(implementation{}.NativeView(window)); again != first {
		t.Fatalf("the second native view is %#x, want %#x", again, first)
	}
	// The framework moves the view into a child window of the window, its content, which a child window of another window that
	// moves into the window stands for.
	content := handleOf(implementation{}.NativeView(topLevelWindow(t)))
	procSetParent.Call(content, uintptr(window))
	procSetParent.Call(first, content)
	if moved := handleOf(implementation{}.NativeView(window)); moved != first {
		t.Fatalf("the native view after the move is %#x, want %#x", moved, first)
	}
}

// contract: platform.windows.native-view.one-view-for-each-window
func TestADestroyedNativeViewIsMadeAgain(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	first := handleOf(implementation{}.NativeView(window))
	procDestroyWindow.Call(first)
	again := handleOf(implementation{}.NativeView(window))
	if again == 0 {
		t.Fatal("the window has no native view after its view was destroyed")
	}
	if valid, _, _ := procIsWindow.Call(again); valid == 0 {
		t.Fatalf("the native view %#x is a destroyed window", again)
	}
}

// contract: platform.windows.native-view.takes-no-pointer
func TestTheNativeViewLeavesThePointerToTheWindowUnderIt(t *testing.T) {
	holdDesktop(t)
	view := handleOf(implementation{}.NativeView(topLevelWindow(t)))
	if hit, _, _ := procSendMessageW.Call(view, wmNcHitTest, 0, 0); hit != htTransparent {
		t.Fatalf("the hit test of the native view answered %#x, want HTTRANSPARENT", hit)
	}
}

// contract: platform.windows.native-view.hidden-child-of-its-window
func TestTheNativeViewOfNoWindowIsNil(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	procDestroyWindow.Call(uintptr(window))
	if view := (implementation{}).NativeView(window); view != nil {
		t.Fatalf("a destroyed window has the native view %p", view)
	}
}

// contract: platform.windows.region-fit.moves-each-edge-inward-to-a-device-pixel
func TestTheFitOfARegionMovesEachEdgeInwardToADevicePixel(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	dpi, _, _ := procGetDpiForWindow.Call(window)
	scale := float64(dpi) / 96
	inward := func(value float64, up bool) float64 {
		if up {
			return math.Ceil(value*scale) / scale
		}
		return math.Floor(value*scale) / scale
	}
	at := platform.Rect{X: 10.3, Y: 5.1, W: 100.6, H: 40.45}
	got, gotScale, err := (implementation{}).AlignRect(platform.Window(window), at)
	if err != nil {
		t.Fatal(err)
	}
	left, top := inward(at.X, true), inward(at.Y, true)
	want := platform.Rect{X: left, Y: top, W: inward(at.X+at.W, false) - left, H: inward(at.Y+at.H, false) - top}
	if got != want || gotScale != scale {
		t.Fatalf("the fit of %+v answered %+v at the scale %v, want %+v at %v", at, got, gotScale, want, scale)
	}
	narrow := platform.Rect{X: 3.1, Y: 3.1, W: 0.2 / scale, H: 0.2 / scale}
	if got, _, err := (implementation{}).AlignRect(platform.Window(window), narrow); err != nil || got.W != 0 || got.H != 0 {
		t.Fatalf("the fit of a region narrower than a device pixel answered %+v, %v, want no size", got, err)
	}
	if _, _, err := (implementation{}).AlignRect(0, at); err == nil || err.Error() != "pixel alignment: the handle names no window" {
		t.Fatalf("the fit of no window answered %v", err)
	}
}
