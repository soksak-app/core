//go:build linux

package linux

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A surface host and a shape that the library refuses are errors of the host and not nil handles: the library writes its reason
// to the application log and returns NULL.
func TestASurfaceHostAndAShapeThatTheLibraryRefusesAreErrors(t *testing.T) {
	savedSurface, savedShape := mainSpSurfaceCreate, shapeCreate
	t.Cleanup(func() { mainSpSurfaceCreate, shapeCreate = savedSurface, savedShape })
	mainSpSurfaceCreate = func(uintptr) unsafe.Pointer { return nil }
	shapeCreate = func(uintptr, float64, float64, float64, float64) unsafe.Pointer { return nil }
	if surface, err := (implementation{}).CreateSurface(1); err == nil {
		t.Fatalf("a refused surface host answered %p without an error", surface)
	}
	if shape, err := (implementation{}).CreateShape(1, 0, 0, 10, 10); err == nil {
		t.Fatalf("a refused shape answered %p without an error", shape)
	}
}

// The frame of a surface host is the four values that the library writes: x, y, width and height.
func TestTheFrameOfASurfaceHostIsTheFrameThatTheLibraryWrites(t *testing.T) {
	saved := mainWebviewGetFrame
	t.Cleanup(func() { mainWebviewGetFrame = saved })
	mainWebviewGetFrame = func(_ unsafe.Pointer, out *float64) {
		copy(unsafe.Slice(out, 4), []float64{20, 31, 100, 60})
	}
	surface := unsafe.Pointer(new(byte))
	if got, want := (implementation{}).SurfaceFrame(surface), (platform.Rect{X: 20, Y: 31, W: 100, H: 60}); got != want {
		t.Fatalf("the surface host has the frame %v, want %v", got, want)
	}
}

// The window overlays reach the library as five values per visible overlay, and a window without a registered main web view is
// refused before the library.
func TestTheWindowOverlaysReachTheLibraryAsTheirVisibleRectangles(t *testing.T) {
	saved := mainSpSurfaceSetWindowOverlays
	t.Cleanup(func() { mainSpSurfaceSetWindowOverlays = saved })
	var given []float64
	mainSpSurfaceSetWindowOverlays = func(_ unsafe.Pointer, rects *float64, count uint64) {
		if count > 0 {
			given = append([]float64(nil), unsafe.Slice(rects, count*5)...)
		}
	}
	overlays := []platform.WindowOverlay{{X: 1, Y: 2, W: 3, H: 4, Visible: true}, {X: 5, Y: 6, W: 7, H: 8}}
	main := unsafe.Pointer(new(byte))
	if err := (implementation{}).SetWindowOverlays(main, overlays); err != nil {
		t.Fatal(err)
	}
	if want := platform.VisibleWindowOverlayRects(overlays); !reflect.DeepEqual(given, want) {
		t.Fatalf("the library received the window overlays %v, want %v", given, want)
	}
	if err := (implementation{}).SetWindowOverlays(nil, overlays); err == nil {
		t.Fatal("window overlays without a main web view were not refused")
	}
}

// The fit of a region to the device pixels is the rectangle and the scale factor that the library writes, in that order.
func TestTheFitOfARegionIsTheRectangleAndTheScaleThatTheLibraryWrites(t *testing.T) {
	saved := modalAligned
	t.Cleanup(func() { modalAligned = saved })
	var asked [5]float64
	modalAligned = func(window uintptr, x, y, width, height float64, out *float64) {
		asked = [5]float64{float64(window), x, y, width, height}
		copy(unsafe.Slice(out, 5), []float64{10.5, 21, 100, 50, 2})
	}
	got, scale, err := (implementation{}).AlignRect(7, platform.Rect{X: 10.4, Y: 20.6, W: 100.2, H: 50.7})
	if err != nil {
		t.Fatalf("the fit failed: %v", err)
	}
	if asked != [5]float64{7, 10.4, 20.6, 100.2, 50.7} {
		t.Fatalf("the library was asked %v", asked)
	}
	if got != (platform.Rect{X: 10.5, Y: 21, W: 100, H: 50}) || scale != 2 {
		t.Fatalf("the fit answered %+v with the scale %v", got, scale)
	}
}
