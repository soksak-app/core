//go:build windows

package windows_test

// Tests of the native web views of the platform of Windows (docs/spec/native-surfaces.md#native-web-views-on-windows) in test windows
// with a main page, whose WebView2 the native test interface creates.

import (
	"fmt"
	"math"
	"net/url"
	"strings"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/platform/windows"
	sys "golang.org/x/sys/windows"
)

var (
	user32              = sys.NewLazySystemDLL("user32.dll")
	procGetClassNameW   = user32.NewProc("GetClassNameW")
	procGetParent       = user32.NewProc("GetParent")
	procGetWindow       = user32.NewProc("GetWindow")
	procGetWindowRect   = user32.NewProc("GetWindowRect")
	procMapWindowPoints = user32.NewProc("MapWindowPoints")
	procIsWindow        = user32.NewProc("IsWindow")
	procIsWindowVisible = user32.NewProc("IsWindowVisible")
	procGetDpiForWindow = user32.NewProc("GetDpiForWindow")
)

const (
	gwChild    = 5
	gwHwndNext = 2
	// nativeWebviewClass is the class of the containers of the native web views of the platform.
	nativeWebviewClass = "soksak-native-webview"
	// webviewBound bounds the waits for the documents and the messages of a native web view, so a WebView2 that never answers fails
	// the test with its reason.
	webviewBound = 30 * time.Second
)

// windowHandle is the window handle that the platform gives as a pointer.
func windowHandle(pointer unsafe.Pointer) uintptr { return *(*uintptr)(unsafe.Pointer(&pointer)) }

// className returns the class name of window.
func className(t *testing.T, window uintptr) string {
	t.Helper()
	name := make([]uint16, 256)
	if length, _, err := procGetClassNameW.Call(window, uintptr(unsafe.Pointer(&name[0])), uintptr(len(name))); length == 0 {
		t.Fatalf("the class of the window %#x: %v", window, err)
	}
	return sys.UTF16ToString(name)
}

// childOrder returns the child windows of parent from the top of their order.
func childOrder(parent uintptr) []uintptr {
	var order []uintptr
	// default: GetWindow answers 0 at the end of the order and sets no error that the order needs.
	child, _, _ := procGetWindow.Call(parent, gwChild)
	for child != 0 {
		order = append(order, child)
		child, _, _ = procGetWindow.Call(child, gwHwndNext)
	}
	return order
}

// above tells whether upper lies above lower in the order of the child windows of parent.
func above(t *testing.T, parent, upper, lower uintptr) bool {
	t.Helper()
	order := childOrder(parent)
	upperAt, lowerAt := -1, -1
	for index, child := range order {
		switch child {
		case upper:
			upperAt = index
		case lower:
			lowerAt = index
		}
	}
	if upperAt < 0 || lowerAt < 0 {
		t.Fatalf("the windows %#x and %#x are not both child windows of %#x: %#x", upper, lower, parent, order)
	}
	return upperAt < lowerAt
}

// rectangle is RECT.
type rectangle struct{ left, top, right, bottom int32 }

// frameIn returns the rectangle of window in the client area of parent, in pixels.
func frameIn(t *testing.T, window, parent uintptr) rectangle {
	t.Helper()
	var frame rectangle
	if done, _, err := procGetWindowRect.Call(window, uintptr(unsafe.Pointer(&frame))); done == 0 {
		t.Fatalf("the rectangle of the window %#x: %v", window, err)
	}
	// default: MapWindowPoints answers 0 also for a move of 0 pixels; the screen and the client area of a test window differ.
	procMapWindowPoints.Call(0, parent, uintptr(unsafe.Pointer(&frame)), 2)
	return frame
}

// createWebview creates a native web view of window with options on the main thread and closes it at the end of the test.
func createWebview(t *testing.T, window platform.Window, options platform.WebviewOptions) unsafe.Pointer {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var view unsafe.Pointer
	onMainThread(func() { view, err = system.CreateWebview(window, options) })
	if err != nil || view == nil {
		t.Fatalf("the platform created no native web view: %v", err)
	}
	t.Cleanup(func() {
		onMainThread(func() {
			// default: IsWindow answers whether the handle names a window and sets no error.
			if exists, _, _ := procIsWindow.Call(windowHandle(view)); exists != 0 {
				system.CloseWebview(view)
			}
		})
	})
	return view
}

// contract: platform.windows.native-webview.child-above-the-surface-hosts
func TestANativeWebViewIsAChildWindowAboveTheSurfaceHostsOfItsWindow(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var first, later, dialog unsafe.Pointer
	var firstErr, laterErr, dialogErr, markErr error
	onMainThread(func() { first, firstErr = system.CreateSurface(window) })
	if firstErr != nil {
		t.Fatalf("the first surface host: %v", firstErr)
	}
	view := createWebview(t, window, platform.WebviewOptions{Identifier: 1, Width: 100, Height: 80})
	container := windowHandle(view)
	onMainThread(func() {
		later, laterErr = system.CreateSurface(window)
		dialog, dialogErr = system.CreateSurface(window)
		if dialogErr == nil {
			markErr = system.MarkDialogSurface(dialog)
		}
	})
	if laterErr != nil || dialogErr != nil || markErr != nil {
		t.Fatalf("the later surface hosts: %v; %v; the dialog mark: %v", laterErr, dialogErr, markErr)
	}
	t.Cleanup(func() {
		onMainThread(func() {
			for _, surface := range []unsafe.Pointer{first, later, dialog} {
				system.CloseSurface(surface)
			}
		})
	})
	var class string
	var parent uintptr
	onMainThread(func() {
		class = className(t, container)
		// default: GetParent answers the parent window of a child window.
		parent, _, _ = procGetParent.Call(container)
	})
	if class != nativeWebviewClass || parent != uintptr(window) {
		t.Fatalf("the native web view is a window of the class %q in %#x, want %q in the window %#x", class, parent, nativeWebviewClass, uintptr(window))
	}
	onMainThread(func() {
		for _, surface := range []unsafe.Pointer{first, later, dialog} {
			if !above(t, uintptr(window), container, windowHandle(surface)) {
				t.Errorf("the surface host %#x lies above the native web view %#x: %#x", windowHandle(surface), container, childOrder(uintptr(window)))
			}
		}
	})

	plain := windows.Window(t, onMainThread, 200, 100)
	var refused error
	onMainThread(func() {
		_, refused = system.CreateWebview(plain, platform.WebviewOptions{Identifier: 2, Width: 10, Height: 10})
	})
	if want := "native webview: the window has no registered main web view"; refused == nil || refused.Error() != want {
		t.Fatalf("a window without a main page answered %v, want %q", refused, want)
	}
}

// contract: platform.windows.native-webview.frame-and-visibility
func TestTheFrameOfANativeWebViewIsInThePixelsOfItsWindowAndItHides(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	view := createWebview(t, window, platform.WebviewOptions{Identifier: 3, X: 10.3, Y: 20.6, Width: 100.4, Height: 50, Hidden: true})
	container := windowHandle(view)
	var scale float64
	var frame rectangle
	var shown bool
	onMainThread(func() {
		// default: GetDpiForWindow answers the DPI of an existing window.
		dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
		scale = float64(dpi) / 96
		frame = frameIn(t, container, uintptr(window))
		// default: IsWindowVisible answers the visibility and sets no error.
		visible, _, _ := procIsWindowVisible.Call(container)
		shown = visible != 0
	})
	edge := func(value float64) int32 { return int32(math.Round(value * scale)) }
	if want := (rectangle{edge(10.3), edge(20.6), edge(110.7), edge(70.6)}); frame != want {
		t.Fatalf("the native web view lies at %+v, want %+v at the scale %v", frame, want, scale)
	}
	if shown {
		t.Fatal("a hidden native web view shows")
	}
	onMainThread(func() {
		system.SetWebviewHidden(view, false)
		system.SetWebviewBounds(view, 0, 0, 30, 40)
		visible, _, _ := procIsWindowVisible.Call(container)
		shown = visible != 0
		frame = frameIn(t, container, uintptr(window))
	})
	if want := (rectangle{0, 0, edge(30), edge(40)}); !shown || frame != want {
		t.Fatalf("the shown native web view shows %v at %+v, want shown at %+v", shown, frame, want)
	}
	onMainThread(func() {
		system.SetWebviewHidden(view, true)
		visible, _, _ := procIsWindowVisible.Call(container)
		shown = visible != 0
	})
	if shown {
		t.Fatal("the native web view shows after it was hidden")
	}
}

// contract: platform.windows.native-webview.loads-against-the-main-page
func TestANativeWebViewLoadsAgainstTheMainPageAndDeliversItsMessages(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	messages := make(chan string, 8)
	commits := make(chan string, 8)
	// The script of the host runs at the start of each document, and the document posts its path and a message that is no string.
	script := `window.chrome.webview.postMessage({ refused: true });
window.chrome.webview.postMessage("started " + location.pathname + location.search);`
	view := createWebview(t, window, platform.WebviewOptions{
		Identifier: 4, Script: script, Width: 100, Height: 80,
		Receive:   func(identifier uint64, body string) { messages <- fmt.Sprintf("%d %s", identifier, body) },
		Committed: func(identifier uint64, address string) { commits <- fmt.Sprintf("%d %s", identifier, address) },
	})
	var navigated, refused bool
	onMainThread(func() {
		navigated = system.NavigateWebview(view, "main-page.html?view")
		refused = system.NavigateWebview(view, "%zz")
	})
	if !navigated || refused {
		t.Fatalf("the navigation answered %v and the navigation to an address that does not resolve %v, want true and false", navigated, refused)
	}
	var committed, message string
	select {
	case committed = <-commits:
	case <-time.After(webviewBound):
		t.Fatalf("the native web view committed no document within %s", webviewBound)
	}
	address, err := url.Parse(strings.TrimPrefix(committed, "4 "))
	if err != nil || !strings.HasPrefix(committed, "4 ") || !strings.HasSuffix(address.Path, "/fixtures/main-page.html") || address.RawQuery != "view" {
		t.Fatalf("the native web view committed %q, want the fixture main-page.html?view beside the main page", committed)
	}
	select {
	case message = <-messages:
	case <-time.After(webviewBound):
		t.Fatalf("the native web view delivered no message within %s", webviewBound)
	}
	if want := "4 started " + address.Path + "?view"; message != want {
		t.Fatalf("the native web view delivered %q, want %q and no message that is not a string", message, want)
	}
}

// contract: platform.windows.native-webview.close-destroys-its-window
func TestTheCloseOfANativeWebViewDestroysItsWindow(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var closedEarly, closedLate unsafe.Pointer
	onMainThread(func() {
		// A view that closes in the step of its creation closes before WebView2 gave its controller.
		closedEarly, err = system.CreateWebview(window, platform.WebviewOptions{Identifier: 5, Width: 10, Height: 10})
		if err == nil {
			system.CloseWebview(closedEarly)
		}
	})
	if err != nil {
		t.Fatalf("the platform created no native web view: %v", err)
	}
	closedLate = createWebview(t, window, platform.WebviewOptions{Identifier: 6, Width: 10, Height: 10})
	var navigated bool
	onMainThread(func() { navigated = system.NavigateWebview(closedLate, "main-page.html") })
	if !navigated {
		t.Fatal("the native web view refused its navigation")
	}
	var exists [2]uintptr
	var refused bool
	onMainThread(func() {
		system.CloseWebview(closedLate)
		exists[0], _, _ = procIsWindow.Call(windowHandle(closedEarly))
		exists[1], _, _ = procIsWindow.Call(windowHandle(closedLate))
		refused = !system.NavigateWebview(closedLate, "main-page.html")
	})
	if exists != [2]uintptr{} || !refused {
		t.Fatalf("the closed native web views exist %v and the navigation of a closed one was refused %v, want no window and a refusal", exists, refused)
	}
}
