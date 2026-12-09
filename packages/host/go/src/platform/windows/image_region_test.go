//go:build windows

package windows

import (
	"encoding/json"
	"math"
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// testImage creates an image region of the surface host host, whose events the test ignores.
func testImage(t *testing.T, host uintptr) uintptr {
	t.Helper()
	image, err := implementation{}.CreateImage(windowPointer(host), "region", func(string) {}, nil)
	if err != nil {
		t.Fatalf("the image region was not created: %v", err)
	}
	return pointerWindow(image)
}

// placedHost places a shown surface host of window at 400 × 300 pixels, 40 and 30 pixels from the origin of its frame coordinates, and
// returns it with the scale of window.
func placedHost(t *testing.T, window platform.Window) (uintptr, float64) {
	t.Helper()
	host := testSurface(t, window)
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	if err := placeSurface(windowPointer(host), 40/scale, 30/scale, 400/scale, 300/scale); err != nil {
		t.Fatal(err)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	return host, scale
}

// frameInParent returns the frame of window in the client area of its parent, in pixels.
func frameInParent(t *testing.T, window uintptr) rect {
	t.Helper()
	frame, err := windowRect(window)
	if err != nil {
		t.Fatal(err)
	}
	parent, _, _ := procGetParent.Call(window)
	at := [2]int32{frame.left, frame.top}
	if done, _, err := procScreenToClient.Call(parent, uintptr(unsafe.Pointer(&at))); done == 0 {
		t.Fatal(err)
	}
	return rect{at[0], at[1], at[0] + frame.right - frame.left, at[1] + frame.bottom - frame.top}
}

// contract: platform.windows.image-region.view-beside-its-host
func TestTheViewOfAnImageRegionIsAHiddenLayeredWindowDirectlyAboveItsHost(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	other := testSurface(t, window)
	view := testImage(t, host)
	if name := windowClassName(t, view); name != imageRegionClass {
		t.Fatalf("the view has the class %q, want %q", name, imageRegionClass)
	}
	if parent, _, _ := procGetParent.Call(view); parent != surfaceHosts.of[host].parent {
		t.Fatalf("the parent of the view is %#x, want the parent of the host %#x", parent, surfaceHosts.of[host].parent)
	}
	if below := relatedWindow(view, gwHwndNext); below != host {
		t.Fatalf("the window below the view is %#x, want its host %#x", below, host)
	}
	if style, _, _ := procGetWindowLongPtrW.Call(view, gwlExStyle); style&wsExLayered == 0 {
		t.Fatal("the view is no layered window")
	}
	if isShown(view) {
		t.Fatal("a new view shows")
	}
	if _, _, _, ok := (implementation{}).RasterImage(windowPointer(view)); ok {
		t.Fatal("a region that was never placed has a raster")
	}
	if (implementation{}).SurfacePlacedImage(windowPointer(view)) {
		t.Fatal("the surface of a host that was never placed is placed")
	}
	if _, err := (implementation{}).CreateImage(windowPointer(view), "region", func(string) {}, nil); err == nil {
		t.Fatal("a view is accepted as a surface host")
	}
	if _, err := (implementation{}).CreateImage(windowPointer(other), "", func(string) {}, nil); err == nil {
		t.Fatal("a region without a name is accepted")
	}
	if err := (implementation{}).SetSurfaceLayer(windowPointer(host), 30); err != nil {
		t.Fatal(err)
	}
	if below := relatedWindow(view, gwHwndNext); below != host {
		t.Fatalf("after the layer of the host the window below the view is %#x, want its host %#x", below, host)
	}
}

// contract: platform.windows.image-region.placed-in-pixels
func TestAnImageRegionIsPlacedAtItsInsetsInThePixelsOfItsHost(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host, scale := placedHost(t, window)
	view := testImage(t, host)
	if err := placeImage(windowPointer(view), 10/scale, 20/scale, 30/scale, 40/scale, true); err != nil {
		t.Fatal(err)
	}
	hostFrame := frameInParent(t, host)
	want := rect{hostFrame.left + 10, hostFrame.top + 20, hostFrame.right - 30, hostFrame.bottom - 40}
	if got := frameInParent(t, view); got != want {
		t.Fatalf("the view lies at %+v, want %+v", got, want)
	}
	if !isShown(view) {
		t.Fatal("a placed and visible region does not show")
	}
	width, height, rasterScale, ok := implementation{}.RasterImage(windowPointer(view))
	if !ok || width != 360 || height != 240 || rasterScale != scale {
		t.Fatalf("the raster is %d × %d at %v (%t), want 360 × 240 at %v", width, height, rasterScale, ok, scale)
	}
	if !(implementation{}).SurfacePlacedImage(windowPointer(view)) {
		t.Fatal("the surface of a placed host is not placed")
	}
	if err := placeImage(windowPointer(view), 10/scale, 20/scale, 30/scale, 40/scale, false); err != nil {
		t.Fatal(err)
	}
	if isShown(view) {
		t.Fatal("a region placed without its show shows")
	}
	if err := placeImage(windowPointer(view), 300/scale, 0, 300/scale, 0, true); err != nil {
		t.Fatal(err)
	}
	if isShown(view) {
		t.Fatal("a region without a pixel on a side shows")
	}
	if _, _, _, ok := (implementation{}).RasterImage(windowPointer(view)); ok {
		t.Fatal("a region without a pixel on a side has a raster")
	}
	for _, inset := range []float64{math.NaN(), math.Inf(1)} {
		if err := placeImage(windowPointer(view), inset, 0, 0, 0, true); err == nil || !strings.Contains(err.Error(), "not finite") {
			t.Fatalf("the inset %v answered %v, want its refusal", inset, err)
		}
	}
}

// contract: platform.windows.image-region.carried-by-its-host
func TestTheHostCarriesItsImageRegions(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host, scale := placedHost(t, window)
	view := testImage(t, host)
	if err := placeImage(windowPointer(view), 10/scale, 20/scale, 30/scale, 40/scale, true); err != nil {
		t.Fatal(err)
	}
	before := frameInParent(t, view)
	if err := placeSurface(windowPointer(host), 140/scale, 80/scale, 400/scale, 300/scale); err != nil {
		t.Fatal(err)
	}
	moved := rect{before.left + 100, before.top + 50, before.right + 100, before.bottom + 50}
	if got := frameInParent(t, view); got != moved {
		t.Fatalf("after the move of the host the view lies at %+v, want %+v", got, moved)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), true)
	if isShown(view) {
		t.Fatal("the view of a hidden host shows")
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	if !isShown(view) {
		t.Fatal("the view of a shown host stays hidden")
	}
	right := platform.DOMOverlay{Left: 200 / scale, Visible: true}
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), []platform.DOMOverlay{right}); err != nil {
		t.Fatal(err)
	}
	// The overlay leaves out the right half of the host from 200 pixels on; the view starts at 10 pixels.
	requireRegion(t, view, "an overlay over the right half of the host", simpleRegion, rect{0, 0, 190, 240})
	if err := clipSurface(windowPointer(host), true, 0, 0, 100/scale, 100/scale); err != nil {
		t.Fatal(err)
	}
	requireRegion(t, view, "a clip of the host", simpleRegion, rect{0, 0, 90, 80})
	implementation{}.CloseSurface(windowPointer(host))
	if exists, _, _ := procIsWindow.Call(view); exists != 0 {
		t.Fatal("the view outlives its host")
	}
	if _, err := (implementation{}).FactsImage(windowPointer(view)); err == nil {
		t.Fatal("the region of a closed host answers its facts")
	}
}

// contract: platform.windows.image-region.facts-and-close
func TestTheFactsOfAnImageRegionAndItsClose(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host, scale := placedHost(t, window)
	view := testImage(t, host)
	if err := placeImage(windowPointer(view), 10/scale, 20/scale, 30/scale, 40/scale, true); err != nil {
		t.Fatal(err)
	}
	implementation{}.SetImageBackground(windowPointer(view), true)
	text, err := implementation{}.FactsImage(windowPointer(view))
	if err != nil {
		t.Fatal(err)
	}
	// The facts read whether the view and each window above it show, as the other systems read the visibility of a view.
	visible, _, _ := procIsWindowVisible.Call(view)
	var facts struct {
		Frame                             struct{ X, Y, Width, Height float64 }
		Visible, Placed, Focused, Blurred bool
		SurfaceScale                      float64
		Layer                             struct{ ContentsScale float64 }
		Error                             *string
	}
	if err := json.Unmarshal([]byte(text), &facts); err != nil {
		t.Fatalf("the facts %s are no JSON: %v", text, err)
	}
	near := func(got, want float64) bool { return got-want < 0.06 && want-got < 0.06 }
	if !near(facts.Frame.X, 50/scale) || !near(facts.Frame.Y, 50/scale) || !near(facts.Frame.Width, 360/scale) ||
		!near(facts.Frame.Height, 240/scale) || facts.Visible != (visible != 0) || !facts.Placed || facts.Focused || !facts.Blurred ||
		!near(facts.SurfaceScale, scale) || !near(facts.Layer.ContentsScale, scale) || facts.Error != nil {
		t.Fatalf("the facts are %s", text)
	}
	implementation{}.CloseImage(windowPointer(view))
	if exists, _, _ := procIsWindow.Call(view); exists != 0 {
		t.Fatal("a closed region keeps its view")
	}
	if _, err := (implementation{}).FactsImage(windowPointer(view)); err == nil || !strings.Contains(err.Error(), "no image region") {
		t.Fatalf("a closed region answered its facts with %v", err)
	}
}
