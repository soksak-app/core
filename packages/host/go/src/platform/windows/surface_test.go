//go:build windows

package windows

import (
	"fmt"
	"math"
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	// The manifest of the test executable declares Windows 10 and 11, so Windows gives a child window WS_EX_LAYERED.
	_ "github.com/soksak-app/core/packages/host/go/src/platform/windows/testmanifest"
	sys "golang.org/x/sys/windows"
)

var procGetRgnBox = gdi32.NewProc("GetRgnBox")

const (
	nullRegion    = 1
	simpleRegion  = 2
	complexRegion = 3
	wsChildShown  = wsChild | wsVisibleStyle
)

// testSurface creates a surface host of window, which the test closes at its end when it still exists.
func testSurface(t *testing.T, window platform.Window) uintptr {
	t.Helper()
	surface, err := implementation{}.CreateSurface(window)
	if err != nil {
		t.Fatalf("the surface host was not created: %v", err)
	}
	host := pointerWindow(surface)
	t.Cleanup(func() {
		if exists, _, _ := procIsWindow.Call(host); exists != 0 {
			procDestroyWindow.Call(host)
		}
	})
	return host
}

// testChild creates a child window of parent with style at the frame x, y, width, height, in pixels.
func testChild(t *testing.T, parent uintptr, style uintptr, x, y, width, height int32) uintptr {
	t.Helper()
	class, _ := sys.UTF16PtrFromString("STATIC")
	child, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, style, uintptr(x), uintptr(y), uintptr(width),
		uintptr(height), parent, 0, 0, 0)
	if child == 0 {
		t.Fatalf("the child window was not created: %v", err)
	}
	return child
}

// windowClassName returns the class name of window.
func windowClassName(t *testing.T, window uintptr) string {
	t.Helper()
	name := make([]uint16, 256)
	if length, _, err := procGetClassNameW.Call(window, uintptr(unsafe.Pointer(&name[0])), uintptr(len(name))); length == 0 {
		t.Fatalf("the class of the window %#x: %v", window, err)
	}
	return sys.UTF16ToString(name)
}

// isShown tells whether window has the style WS_VISIBLE, which it keeps while its parent is hidden.
func isShown(window uintptr) bool {
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlStyle)
	return style&wsVisibleStyle != 0
}

// regionOf returns the kind of the window region of window and its bounding box in the pixels of the window.
func regionOf(t *testing.T, window uintptr) (int, rect) {
	t.Helper()
	region, _, err := procCreateRectRgn.Call(0, 0, 0, 0)
	if region == 0 {
		t.Fatalf("a region was not created: %v", err)
	}
	defer procDeleteObject.Call(region)
	kind, _, _ := procGetWindowRgn.Call(window, region)
	var box rect
	procGetRgnBox.Call(region, uintptr(unsafe.Pointer(&box)))
	return int(kind), box
}

// requireRegion fails the test when the window region of host is not of kind with the bounding box want.
func requireRegion(t *testing.T, host uintptr, step string, kind int, want rect) {
	t.Helper()
	got, box := regionOf(t, host)
	if got != kind || (kind != nullRegion && box != want) {
		t.Fatalf("%s: the region of the host is of kind %d with the box %+v, want the kind %d with the box %+v", step, got, box, kind, want)
	}
}

// childrenFromTop returns the child windows of parent from the top of their order.
func childrenFromTop(parent uintptr) []uintptr {
	var children []uintptr
	for child := relatedWindow(parent, gwChild); child != 0; child = relatedWindow(child, gwHwndNext) {
		children = append(children, child)
	}
	return children
}

// contract: platform.windows.surface-host.hidden-child-of-the-holder
func TestASurfaceHostIsAHiddenChildOfTheWindowOfItsMainWebView(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	webviewsMu.Lock()
	webviews[window].main = true
	webviewsMu.Unlock()
	host := testSurface(t, platform.Window(window))
	if parent, _, _ := procGetParent.Call(host); parent != window {
		t.Fatalf("the surface host %#x has the parent %#x, want the window of the main web view %#x", host, parent, window)
	}
	if name := windowClassName(t, host); name != surfaceHostClass {
		t.Fatalf("the surface host has the class %q, want %q", name, surfaceHostClass)
	}
	if isShown(host) {
		t.Fatal("a new surface host shows")
	}
	requireRegion(t, host, "a new host", nullRegion, rect{})
}

// contract: platform.windows.surface-host.hidden-child-of-the-holder
func TestASurfaceHostOfAWindowWithoutAMainWebViewIsInItsNativeView(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	host := testSurface(t, window)
	if parent, _, _ := procGetParent.Call(host); parent != view {
		t.Fatalf("the surface host %#x has the parent %#x, want the native view %#x", host, parent, view)
	}
}

// contract: platform.windows.surface-host.hidden-child-of-the-holder
func TestAWindowWithoutAMainWebViewOrANativeViewHasNoSurfaceHost(t *testing.T) {
	holdDesktop(t)
	surface, err := implementation{}.CreateSurface(topLevelWindow(t))
	if err == nil || !strings.Contains(err.Error(), "has no main web view and no native view") {
		t.Fatalf("the creation answered %p and %v, want the refusal of a window without a holder", surface, err)
	}
}

// contract: surface-host.dialog-host-stays-on-top
func TestASurfaceHostLiesAboveTheOtherChildWindowsAndBelowTheDialogHost(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	// The child window stands for the window of the main web view, which the framework creates before the hosts.
	content := testChild(t, view, wsChild, 0, 0, 100, 100)
	first := testSurface(t, window)
	if order := childrenFromTop(view); len(order) != 2 || order[0] != first || order[1] != content {
		t.Fatalf("the order from the top is %#x, want the host %#x above the content %#x", order, first, content)
	}
	if err := (implementation{}).MarkDialogSurface(windowPointer(first)); err != nil {
		t.Fatalf("the dialog mark failed: %v", err)
	}
	second := testSurface(t, window)
	third := testSurface(t, window)
	if order := childrenFromTop(view); len(order) != 4 || order[0] != first || order[1] != third || order[2] != second || order[3] != content {
		t.Fatalf("the order from the top is %#x, want the dialog host %#x, the hosts %#x and %#x below it, and the content %#x", order,
			first, third, second, content)
	}
}

// contract: platform.windows.surface-host.frame-in-pixels-of-the-window
func TestTheFrameOfASurfaceHostIsRoundedToThePixelsOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	host := testSurface(t, window)
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	implementation{}.SetSurfaceBounds(windowPointer(host), 10.3, 20.6, 100.2, 50.5)
	want := rect{
		left: int32(math.Round(10.3 * scale)), top: int32(math.Round(20.6 * scale)),
		right: int32(math.Round(110.5 * scale)), bottom: int32(math.Round(71.1 * scale)),
	}
	origin, err := windowRect(view)
	if err != nil {
		t.Fatal(err)
	}
	frame, err := windowRect(host)
	if err != nil {
		t.Fatal(err)
	}
	placed := rect{frame.left - origin.left, frame.top - origin.top, frame.right - origin.left, frame.bottom - origin.top}
	if placed != want {
		t.Fatalf("the host lies at %+v in the native view, want %+v", placed, want)
	}
	read := implementation{}.SurfaceFrame(windowPointer(host))
	expected := platform.Rect{X: float64(want.left) / scale, Y: float64(want.top) / scale, W: float64(want.right-want.left) / scale,
		H: float64(want.bottom-want.top) / scale}
	if read != expected {
		t.Fatalf("the frame of the host reads %+v, want %+v", read, expected)
	}
}

// contract: platform.windows.surface-host.shows-without-the-keyboard
func TestASurfaceHostShowsWithoutTakingTheKeyboardAndHides(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	focus, _, _ := procGetFocus.Call()
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	if !isShown(host) {
		t.Fatal("the host does not show after its show")
	}
	if now, _, _ := procGetFocus.Call(); now != focus {
		t.Fatalf("the show moved the keyboard focus from %#x to %#x", focus, now)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), true)
	if isShown(host) {
		t.Fatal("the host shows after its hide")
	}
}

// contract: platform.windows.surface-host.region-is-its-shown-content
func TestTheRegionOfASurfaceHostIsItsShownChildWindows(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	implementation{}.SetSurfaceBounds(windowPointer(host), 0, 0, 400, 300)
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	child := testChild(t, host, wsChildShown, 10, 10, 50, 20)
	requireRegion(t, host, "a shown child", simpleRegion, rect{10, 10, 60, 30})
	procSetWindowPos.Call(child, 0, 30, 40, 0, 0, swpNoSize|swpNoZOrder|swpNoActivate)
	requireRegion(t, host, "a moved child", simpleRegion, rect{30, 40, 80, 60})
	procSetWindowPos.Call(child, 0, 0, 0, 70, 25, swpNoMove|swpNoZOrder|swpNoActivate)
	requireRegion(t, host, "a sized child", simpleRegion, rect{30, 40, 100, 65})
	procShowWindow.Call(child, swHide)
	requireRegion(t, host, "a hidden child", nullRegion, rect{})
	procShowWindow.Call(child, swShowNA)
	requireRegion(t, host, "a child shown again", simpleRegion, rect{30, 40, 100, 65})
	hidden := testChild(t, host, wsChild, 200, 100, 40, 40)
	requireRegion(t, host, "a hidden second child", simpleRegion, rect{30, 40, 100, 65})
	procShowWindow.Call(hidden, swShowNA)
	requireRegion(t, host, "two shown children", complexRegion, rect{30, 40, 240, 140})
	procDestroyWindow.Call(hidden)
	requireRegion(t, host, "a destroyed child", simpleRegion, rect{30, 40, 100, 65})
	scale := func() float64 { dpi, _, _ := procGetDpiForWindow.Call(uintptr(window)); return float64(dpi) / 96 }()
	implementation{}.SetSurfaceClip(windowPointer(host), true, 0, 0, 50/scale, 300/scale)
	requireRegion(t, host, "a clipped child", simpleRegion, rect{30, 40, 50, 65})
	implementation{}.SetSurfaceClip(windowPointer(host), false, 0, 0, 0, 0)
	requireRegion(t, host, "an unclipped child", simpleRegion, rect{30, 40, 100, 65})
	procDestroyWindow.Call(child)
	requireRegion(t, host, "no child", nullRegion, rect{})
	// A show of a child window of a hidden host sends no WM_WINDOWPOSCHANGED, so the show of the host reads the child.
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), true)
	testChild(t, host, wsChildShown, 5, 5, 20, 20)
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	requireRegion(t, host, "a child shown while the host was hidden", simpleRegion, rect{5, 5, 25, 25})
}

// contract: platform.windows.surface-host.closed-host-is-refused
func TestAClosedSurfaceHostIsRefused(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	implementation{}.CloseSurface(windowPointer(host))
	if exists, _, _ := procIsWindow.Call(host); exists != 0 {
		t.Fatal("the closed host is a window")
	}
	if err := (implementation{}).MarkDialogSurface(windowPointer(host)); err == nil || !strings.Contains(err.Error(), "is no surface host") {
		t.Fatalf("the dialog mark of a closed host answered %v, want its refusal", err)
	}
	other := testSurface(t, window)
	procDestroyWindow.Call(uintptr(window))
	if _, err := surfaceOf(windowPointer(other), "the read"); err == nil {
		t.Fatal("the host of a destroyed window is still a surface host")
	}
}

// contract: platform.windows.surface-host.region-leaves-out-the-dom-overlays
func TestTheRegionOfASurfaceHostLeavesOutItsVisibleDOMOverlays(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	implementation{}.SetSurfaceBounds(windowPointer(host), 0, 0, 400/scale, 300/scale)
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	testChild(t, host, wsChildShown, 0, 0, 400, 300)
	requireRegion(t, host, "no overlay", simpleRegion, rect{0, 0, 400, 300})
	right := platform.DOMOverlay{Left: 200 / scale, Visible: true}
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{right}); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, host, "an overlay over the right half", simpleRegion, rect{0, 0, 200, 300})
	hidden := right
	hidden.Visible = false
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{hidden}); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, host, "a hidden overlay", simpleRegion, rect{0, 0, 400, 300})
	middle := platform.DOMOverlay{Left: 100 / scale, Top: 100 / scale, Right: 100 / scale, Bottom: 100 / scale, Visible: true}
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{hidden, middle}); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, host, "an overlay in the middle", complexRegion, rect{0, 0, 400, 300})
	left := platform.DOMOverlay{Right: 200 / scale, Visible: true}
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{left}); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, host, "an overlay over the left half", simpleRegion, rect{200, 0, 400, 300})
	// The right inset counts from the right edge of the frame, so the overlay narrows with the host.
	implementation{}.SetSurfaceBounds(windowPointer(host), 0, 0, 300/scale, 300/scale)
	requireRegion(t, host, "the overlay of a narrower host", simpleRegion, rect{100, 0, 400, 300})
	err := implementation{}.SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{{Left: math.NaN(), Visible: true}})
	if err == nil || !strings.Contains(err.Error(), "has no finite insets") {
		t.Fatalf("the overlay without finite insets answered %v, want its refusal", err)
	}
	requireRegion(t, host, "a refused overlay", simpleRegion, rect{100, 0, 400, 300})
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), nil); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, host, "no overlay again", simpleRegion, rect{0, 0, 400, 300})
}

// contract: platform.windows.surface-host.region-leaves-out-the-window-overlays
func TestTheRegionOfASurfaceHostLeavesOutTheWindowOverlaysOfItsWindow(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	// overlay is a rectangle of the window, given in pixels, as a window overlay.
	overlay := func(x, y, w, h float64, visible, cut bool) platform.WindowOverlay {
		return platform.WindowOverlay{X: x / scale, Y: y / scale, W: w / scale, H: h / scale, Visible: visible, Cut: cut}
	}
	set := func(step string, overlays ...platform.WindowOverlay) {
		t.Helper()
		if err := (implementation{}).SetWindowOverlays(window, overlays); err != nil {
			t.Fatalf("%s: the window overlays were not set: %v", step, err)
		}
	}
	// The host lies at 100, 50 of the window, so the overlays count from that origin in the host.
	implementation{}.SetSurfaceBounds(windowPointer(host), 100/scale, 50/scale, 400/scale, 300/scale)
	testChild(t, host, wsChildShown, 0, 0, 400, 300)
	requireRegion(t, host, "no overlay", simpleRegion, rect{0, 0, 400, 300})
	set("right half", overlay(300, 50, 200, 300, true, true))
	requireRegion(t, host, "an overlay over the right half of the host", simpleRegion, rect{0, 0, 200, 300})
	// A region decides the drawing and the pointer together, so an overlay without cut is left out as well.
	set("left half", overlay(100, 50, 200, 300, true, false))
	requireRegion(t, host, "an overlay without cut over the left half of the host", simpleRegion, rect{200, 0, 400, 300})
	set("hidden", overlay(100, 50, 200, 300, false, true))
	requireRegion(t, host, "a hidden overlay", simpleRegion, rect{0, 0, 400, 300})
	// An overlay outside the host leaves nothing out of it.
	set("beside", overlay(0, 0, 100, 50, true, true))
	requireRegion(t, host, "an overlay beside the host", simpleRegion, rect{0, 0, 400, 300})
	// A host created after the overlays leaves them out as well.
	set("top", overlay(0, 0, 600, 150, true, true))
	requireRegion(t, host, "an overlay over the top of the host", simpleRegion, rect{0, 100, 400, 300})
	later := testSurface(t, window)
	implementation{}.SetSurfaceBounds(windowPointer(later), 0, 0, 200/scale, 200/scale)
	testChild(t, later, wsChildShown, 0, 0, 200, 200)
	requireRegion(t, later, "the overlay of a later host", simpleRegion, rect{0, 150, 200, 200})
	infinite := overlay(0, 0, 10, 10, true, true)
	infinite.X = math.NaN()
	err := implementation{}.SetWindowOverlays(window, []platform.WindowOverlay{infinite})
	if err == nil || !strings.Contains(err.Error(), "is no rectangle") {
		t.Fatalf("the overlay without a finite origin answered %v, want its refusal", err)
	}
	requireRegion(t, host, "a refused overlay", simpleRegion, rect{0, 100, 400, 300})
	set("none")
	requireRegion(t, host, "no overlay again", simpleRegion, rect{0, 0, 400, 300})
}

// contract: platform.windows.surface-host.region-leaves-out-the-window-overlays
func TestTheWindowOverlaysOfNoWindowAreRefused(t *testing.T) {
	holdDesktop(t)
	if err := (implementation{}).SetWindowOverlays(0, nil); err == nil || err.Error() != "cannot set window overlays without a window" {
		t.Fatalf("the window overlays of the handle 0: error %v", err)
	}
	window := topLevelWindow(t)
	destroyTestWindow(t, uintptr(window))
	want := fmt.Sprintf("window overlays: the window %#x is gone", uintptr(window))
	if err := (implementation{}).SetWindowOverlays(window, nil); err == nil || err.Error() != want {
		t.Fatalf("the window overlays of a destroyed window: error %v, want %q", err, want)
	}
}

var procGetLayeredWindowAttributes = user32.NewProc("GetLayeredWindowAttributes")

// layeredChildren tells whether this process may make a child window layered, which needs the declaration of Windows 8 or later in the
// manifest of its executable.
func layeredChildren(t *testing.T, parent uintptr) bool {
	t.Helper()
	probe := testChild(t, parent, wsChild, 0, 0, 10, 10)
	defer procDestroyWindow.Call(probe)
	procSetWindowLongPtrW.Call(probe, gwlExStyle, wsExLayered)
	done, _, _ := procSetLayeredWindowAttributes.Call(probe, 0, 255, lwaAlpha)
	return done != 0
}

// contract: platform.windows.surface-host.opacity-is-a-layered-child
func TestTheOpacityOfASurfaceHostIsItsLayeredAlpha(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	host := testSurface(t, window)
	for _, alpha := range []float64{-0.1, 1.1, math.NaN()} {
		if err := setSurfaceAlpha(windowPointer(host), alpha); err == nil || !strings.Contains(err.Error(), "outside 0 to 1") {
			t.Fatalf("the opacity %v answered %v, want its refusal", alpha, err)
		}
	}
	err := setSurfaceAlpha(windowPointer(host), 0.5)
	if !layeredChildren(t, view) {
		if err == nil || !strings.Contains(err.Error(), "manifest of the application") {
			t.Fatalf("the opacity of a process without layered child windows answered %v, want the refusal that names the manifest", err)
		}
		return
	}
	if err != nil {
		t.Fatal(err)
	}
	style, _, _ := procGetWindowLongPtrW.Call(host, gwlExStyle)
	var alpha byte
	var flags uint32
	procGetLayeredWindowAttributes.Call(host, 0, uintptr(unsafe.Pointer(&alpha)), uintptr(unsafe.Pointer(&flags)))
	if style&wsExLayered == 0 || alpha != 128 || flags&lwaAlpha == 0 {
		t.Fatalf("the host at the opacity 0.5 has the extended style %#x and the alpha %d, want a layered window with the alpha 128", style,
			alpha)
	}
	if err := setSurfaceAlpha(windowPointer(host), 1); err != nil {
		t.Fatal(err)
	}
	if style, _, _ := procGetWindowLongPtrW.Call(host, gwlExStyle); style&wsExLayered != 0 {
		t.Fatal("the host at the opacity 1 is a layered window")
	}
}

// The test executable embeds the manifest of the package testmanifest, so the tests of layered child windows run their whole
// measurement instead of the refusal of a process without the declaration.
//
// contract: platform.windows.test-executable.may-make-layered-child-windows
func TestTheTestExecutableMakesLayeredChildWindows(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	if !layeredChildren(t, handleOf(implementation{}.NativeView(window))) {
		t.Fatal("the test executable may not make a child window layered: its manifest declares no Windows 8 or later")
	}
}

// contract: platform.windows.surface-host.retained-host-outlives-its-close
func TestARetainedSurfaceHostOutlivesItsCloseUntilItsLastRelease(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	system := implementation{}
	system.RetainView(windowPointer(host))
	system.RetainView(windowPointer(host))
	system.CloseSurface(windowPointer(host))
	if exists, _, _ := procIsWindow.Call(host); exists == 0 {
		t.Fatal("the close destroyed a retained host")
	}
	if visible, _, _ := procIsWindowVisible.Call(host); visible != 0 {
		t.Fatal("the closed retained host is visible")
	}
	system.ReleaseView(windowPointer(host))
	if exists, _, _ := procIsWindow.Call(host); exists == 0 {
		t.Fatal("the first of two releases destroyed the closed host")
	}
	system.ReleaseView(windowPointer(host))
	if exists, _, _ := procIsWindow.Call(host); exists != 0 {
		t.Fatal("the last release kept the closed host")
	}

	open := testSurface(t, window)
	system.RetainView(windowPointer(open))
	system.ReleaseView(windowPointer(open))
	if exists, _, _ := procIsWindow.Call(open); exists == 0 {
		t.Fatal("the release of a host that was not closed destroyed it")
	}
	system.RetainView(windowPointer(open))
	procDestroyWindow.Call(uintptr(window))
	if _, err := surfaceOf(windowPointer(open), "the read"); err == nil {
		t.Fatal("a retained host of a destroyed window is still a surface host")
	}
}

// A surface operation without a result has no caller to answer, so it stores its failure in the records of the native layer.
// contract: platform.windows.surface-host.failure-without-a-caller-is-recorded
func TestAFailureOfASurfaceHostWithoutACallerIsRecorded(t *testing.T) {
	holdDesktop(t)
	captureNativeRecords()
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	gone := testSurface(t, window)
	procDestroyWindow.Call(gone)
	from := recordCount()
	implementation{}.SetSurfaceHiddenHandle(windowPointer(gone), false)
	want := fmt.Sprintf("the visibility: %#x is no surface host", gone)
	nativeRecords.Lock()
	var records []string
	for _, record := range nativeRecords.all[from:] {
		if record.fields["where"] == "surface host" {
			records = append(records, fmt.Sprintf("%s %v", record.event, record.fields["text"]))
		}
	}
	nativeRecords.Unlock()
	if fmt.Sprint(records) != fmt.Sprint([]string{"native.record.error " + want}) {
		t.Fatalf("records %v, want one native.record.error %q", records, want)
	}
}
