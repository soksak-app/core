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
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	windowsplatform "github.com/soksak-app/core/packages/host/go/src/platform/windows"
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
	procGetWindowTextW  = user32.NewProc("GetWindowTextW")
	procGetWindowRgn    = user32.NewProc("GetWindowRgn")
	procGetFocus        = user32.NewProc("GetFocus")
	procIsChild         = user32.NewProc("IsChild")
	gdi32               = sys.NewLazySystemDLL("gdi32.dll")
	procCreateRectRgn   = gdi32.NewProc("CreateRectRgn")
	procPtInRegion      = gdi32.NewProc("PtInRegion")
	procGetRgnBox       = gdi32.NewProc("GetRgnBox")
	procDeleteObject    = gdi32.NewProc("DeleteObject")
)

const (
	gwChild    = 5
	gwHwndNext = 2
	// nativeWebviewClass is the class of the containers of the native web views of the platform.
	nativeWebviewClass = "soksak-native-webview"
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
	// The commit and the message are the events; the time limit of the test runner bounds a WebView2 that never answers.
	committed := <-commits
	address, err := url.Parse(strings.TrimPrefix(committed, "4 "))
	if err != nil || !strings.HasPrefix(committed, "4 ") || !strings.HasSuffix(address.Path, "/fixtures/main-page.html") || address.RawQuery != "view" {
		t.Fatalf("the native web view committed %q, want the fixture main-page.html?view beside the main page", committed)
	}
	message := <-messages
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

// windowRegion returns the window region of window as a region of its own and its type, ERROR (0) for a window without a region. It
// runs on the main thread, and the caller deletes the region.
func windowRegion(window uintptr) (region, kind uintptr) {
	// default: CreateRectRgn of an empty rectangle answers a region unless the system has no GDI object left, which fails the test below.
	region, _, _ = procCreateRectRgn.Call(0, 0, 0, 0)
	// default: GetWindowRgn answers the type of the region, and ERROR for a window without a region.
	kind, _, _ = procGetWindowRgn.Call(window, region)
	return region, kind
}

// presented waits for the presentation update of view, which comes after the operations that the view received before it.
func presented(t *testing.T, system platform.Platform, view unsafe.Pointer) {
	t.Helper()
	done := make(chan struct{})
	var started bool
	onMainThread(func() { started = system.AfterViewPresentation(view, func() { close(done) }) })
	if !started {
		t.Fatal("the platform started no presentation wait of the native web view")
	}
	// The presentation update is the event; the time limit of the test runner bounds a WebView2 that never answers.
	<-done
}

// contract: platform.windows.native-webview.modal-pane-and-corners
func TestAModalNamesItsPaneAndRoundsItsCornersAtTheDPIOfItsWindow(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	view := createWebview(t, window, platform.WebviewOptions{Identifier: 7, Width: 100, Height: 80})
	container := windowHandle(view)
	var title string
	var kind, corner, middle uintptr
	var box, grown rectangle
	var grownKind, squareKind uintptr
	var scale float64
	onMainThread(func() {
		system.ConfigureModal(view, "Picker", 8)
		text := make([]uint16, 64)
		// default: GetWindowTextW answers the length of the text it copied, 0 for a window without text.
		procGetWindowTextW.Call(container, uintptr(unsafe.Pointer(&text[0])), uintptr(len(text)))
		title = sys.UTF16ToString(text)
		// default: GetDpiForWindow answers the DPI of an existing window.
		dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
		scale = float64(dpi) / 96
		region, got := windowRegion(container)
		kind = got
		// default: PtInRegion answers whether the point lies in the region.
		corner, _, _ = procPtInRegion.Call(region, 0, 0)
		middle, _, _ = procPtInRegion.Call(region, uintptr(50*scale), uintptr(40*scale))
		// default: GetRgnBox answers the type of the region and fills its bounding box.
		procGetRgnBox.Call(region, uintptr(unsafe.Pointer(&box)))
		procDeleteObject.Call(region)

		system.SetWebviewBounds(view, 0, 0, 150, 90)
		region, grownKind = windowRegion(container)
		procGetRgnBox.Call(region, uintptr(unsafe.Pointer(&grown)))
		procDeleteObject.Call(region)

		system.ConfigureModal(view, "Picker", 0)
		region, squareKind = windowRegion(container)
		procDeleteObject.Call(region)
	})
	if title != "Picker" {
		t.Fatalf("the container of the modal has the text %q, want the title Picker", title)
	}
	const complexRegion, noRegion = 3, 0
	width, height := int32(math.Round(100*scale)), int32(math.Round(80*scale))
	if kind != complexRegion || corner != 0 || middle == 0 || box != (rectangle{0, 0, width, height}) {
		t.Fatalf("the region of the modal has the type %d, the corner %d, the middle %d and the box %v, want a rounded region of %dx%d", kind, corner, middle, box, width, height)
	}
	if want := (rectangle{0, 0, int32(math.Round(150 * scale)), int32(math.Round(90 * scale))}); grownKind != complexRegion || grown != want {
		t.Fatalf("the region of the modal after its new size has the type %d and the box %v, want a rounded region of %v", grownKind, grown, want)
	}
	if squareKind != noRegion {
		t.Fatalf("the modal with the radius 0 has a region of the type %d, want none", squareKind)
	}
}

// contract: platform.windows.native-webview.modal-keyboard
func TestTheKeyboardMoveIntoAModalRaisesItAndItsReturnGoesToTheWorkbench(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	first := createWebview(t, window, platform.WebviewOptions{Identifier: 8, Width: 100, Height: 80})
	second := createWebview(t, window, platform.WebviewOptions{Identifier: 9, Width: 100, Height: 80})
	inside := func(container uintptr) bool {
		// default: GetFocus answers the focus window of the thread, and IsChild whether it lies in the container.
		focus, _, _ := procGetFocus.Call()
		child, _, _ := procIsChild.Call(container, focus)
		return focus == container || child != 0
	}
	onMainThread(func() { system.FocusModal(first, true) })
	presented(t, system, first)
	var raised, focused bool
	onMainThread(func() {
		raised = above(t, uintptr(window), windowHandle(first), windowHandle(second))
		focused = inside(windowHandle(first))
	})
	if !raised || !focused {
		t.Fatalf("the modal that took the keyboard lies above the later one %v and holds the focus %v, want both: %#x", raised, focused, childOrder(uintptr(window)))
	}
	// The return of a modal keeps the keyboard in another modal that holds it.
	var kept bool
	onMainThread(func() { system.FocusModal(second, true) })
	presented(t, system, second)
	onMainThread(func() {
		system.FocusModal(first, false)
		kept = inside(windowHandle(second))
	})
	if !kept {
		t.Fatal("the return of a modal took the keyboard from the modal that holds it")
	}
	// The return of the modal that holds the keyboard gives it to the main web view of the window.
	var returned bool
	onMainThread(func() {
		system.FocusModal(second, false)
		returned = !inside(windowHandle(first)) && !inside(windowHandle(second)) && inside(uintptr(window))
	})
	if !returned {
		t.Fatal("the return of the modal did not give the keyboard to the workbench of its window")
	}
}

// settled requests the settled wait of window and returns the channel of its answer.
func settled(t *testing.T, system platform.Platform, window platform.Window) <-chan error {
	t.Helper()
	answered := make(chan error, 1)
	var err error
	onMainThread(func() {
		var present unsafe.Pointer
		if present, err = system.MainPresentation(window); err != nil {
			return
		}
		err = system.AfterSettled(window, present, func(_ float64, failure error) { answered <- failure })
	})
	if err != nil {
		t.Fatalf("the settled wait did not start: %v", err)
	}
	return answered
}

// contract: platform.windows.native-webview.settled-wait-waits-for-the-modals
func TestTheSettledWaitOfAWindowWaitsForItsShownModalsAndNotForAClosedOne(t *testing.T) {
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "main-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	shown := createWebview(t, window, platform.WebviewOptions{Identifier: 10, Width: 100, Height: 80})
	closing := createWebview(t, window, platform.WebviewOptions{Identifier: 11, Width: 100, Height: 80})
	presented(t, system, shown)
	presented(t, system, closing)
	// The answer of the wait is its event; the time limit of the test runner bounds a wait that never answers.
	if err := <-settled(t, system, window); err != nil {
		t.Fatalf("the settled wait of a window with a shown modal failed: %v", err)
	}
	answered := settled(t, system, window)
	onMainThread(func() { system.CloseWebview(closing) })
	if err := <-answered; err != nil {
		t.Fatalf("the settled wait of a window whose modal closed during the wait failed: %v", err)
	}
}

// inputWindow is a test window whose main page is the input page, with a native web view at the frame x, y, width, height that shows
// the input page named modal. The page messages of each web view arrive in their order, after the first message of each page.
type inputWindow struct {
	window        platform.Window
	view          unsafe.Pointer
	main, modal   <-chan string
	system        platform.Platform
	viewContainer uintptr
}

// newInputWindow opens the input window with a native web view of identifier at the frame x, y, width, height.
func newInputWindow(t *testing.T, identifier uint64, x, y, width, height float64) inputWindow {
	t.Helper()
	window := windows.WindowWithMainPage(t, onMainThread, 320, 200, "input-page.html")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var main <-chan string
	onMainThread(func() { main = windows.MainPageMessages(window) })
	modal := make(chan string, 64)
	view := createWebview(t, window, platform.WebviewOptions{Identifier: identifier, X: x, Y: y, Width: width, Height: height,
		Receive: func(_ uint64, body string) { modal <- body }})
	var navigated bool
	onMainThread(func() { navigated = system.NavigateWebview(view, "input-page.html?modal") })
	if !navigated {
		t.Fatal("the native web view refused its navigation")
	}
	// The first message of each page is its start, which comes after its listeners; the message is the event, and the time limit of the
	// test runner bounds a page that never starts.
	for _, start := range []struct {
		messages <-chan string
		want     string
	}{{main, "main ready"}, {modal, "modal ready"}} {
		if got := <-start.messages; got != start.want {
			t.Fatalf("the page started with the message %q, want %q", got, start.want)
		}
	}
	return inputWindow{window: window, view: view, main: main, modal: modal, system: system, viewContainer: windowHandle(view)}
}

// next returns the next message of either page; a delivery to one page alone sends a message to that page alone.
func (w inputWindow) next() string {
	// The message is the event of the delivery; the time limit of the test runner bounds an input that no page receives.
	select {
	case message := <-w.main:
		return message
	case message := <-w.modal:
		return message
	}
}

// pointer injects a press (phase 1) or a release (phase 3) of the left button at x, y and returns its result and the web view that
// it answers.
func (w inputWindow) pointer(t *testing.T, phase int, x, y float64) (platform.PointerResult, uintptr) {
	t.Helper()
	type answer struct {
		result platform.PointerResult
		view   uintptr
	}
	answered := make(chan answer, 1)
	var err error
	onMainThread(func() {
		err = w.system.InjectPointer(w.window, "test", x, y, phase, 0, 0, 0, 1, func(result platform.PointerResult, _ platform.ButtonHeld, view uintptr) {
			answered <- answer{result, view}
		})
	})
	if err != nil {
		t.Fatalf("the pointer input at (%g, %g) was refused: %v", x, y, err)
	}
	// The answer of the receipt is the event; the time limit of the test runner bounds a web view that never answers.
	got := <-answered
	return got.result, got.view
}

// contract: platform.windows.native-webview.pointer-goes-to-the-view-under-its-point
func TestAnInjectedPressGoesToTheNativeWebViewUnderItsPoint(t *testing.T) {
	w := newInputWindow(t, 12, 40, 40, 100, 80)
	const press, release = 1, 3
	steps := []struct {
		phase   int
		x, y    float64
		view    uintptr
		message string
	}{
		{press, 60, 70, w.viewContainer, "modal pointerdown 20 30"},
		// The release of a press goes to the web view of the press also outside it.
		{release, 250, 170, w.viewContainer, "modal pointerup 210 130"},
		{press, 250, 170, 0, "main pointerdown 250 170"},
		{release, 250, 170, 0, "main pointerup 250 170"},
	}
	for _, step := range steps {
		result, view := w.pointer(t, step.phase, step.x, step.y)
		if result != platform.PointerDelivered || view != step.view {
			t.Fatalf("the input of the phase %d at (%g, %g) answered %v with the web view %#x, want delivered with %#x", step.phase, step.x,
				step.y, result, view, step.view)
		}
		if got := w.next(); got != step.message {
			t.Fatalf("the input of the phase %d at (%g, %g) gave the message %q, want %q", step.phase, step.x, step.y, got, step.message)
		}
	}
}

// contract: platform.windows.native-webview.keys-go-to-the-view-with-the-focus
func TestAnInjectedKeyGoesToTheNativeWebViewThatHoldsTheFocus(t *testing.T) {
	// A key goes to the system while its window is the foreground window, and the system gives it only to the windows of the input
	// desktop.
	switch desktop, err := windowsplatform.InputDesktop(); {
	case err != nil:
		t.Fatalf("the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is one that this user cannot open (%v): unlock the session and end its screen saver", err)
	case desktop != "Default":
		t.Fatalf("the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is %q: unlock the session and end its screen saver", desktop)
	}
	w := newInputWindow(t, 13, 40, 40, 100, 80)
	onMainThread(func() { w.system.FocusModal(w.view, true) })
	presented(t, w.system, w.view)
	key := func(name string) {
		t.Helper()
		for _, down := range []bool{true, false} {
			var result platform.PointerResult
			var reason string
			var err error
			onMainThread(func() { result, reason, err = w.system.InjectKey(w.window, name, "", 0, down) })
			if err != nil || result != platform.PointerDelivered {
				t.Fatalf("the key %s (down %v) answered %v (%s): %v", name, down, result, reason, err)
			}
		}
	}
	expect := func(want ...string) {
		t.Helper()
		for _, message := range want {
			if got := w.next(); got != message {
				t.Fatalf("the pages gave the message %q, want %q", got, message)
			}
		}
	}
	key("a")
	expect("modal keydown a", "modal input a")
	const insert = 1
	var result platform.PointerResult
	var err error
	onMainThread(func() { result, err = w.system.InjectText(w.window, insert, "b", 0, 0, -1, 0) })
	if err != nil || result != platform.PointerDelivered {
		t.Fatalf("the text b answered %v: %v", result, err)
	}
	expect("modal input ab")
	// The return of the keyboard to the workbench gives the keys to the main web view.
	onMainThread(func() { w.system.FocusModal(w.view, false) })
	key("c")
	expect("main keydown c", "main input c")
}
