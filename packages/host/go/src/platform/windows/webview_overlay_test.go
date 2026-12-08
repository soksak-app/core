//go:build windows

package windows

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: view.overlays.native-mask-values
// The overlay mask of a view surface on Windows is the window region of its surface host, which takes the left, top, right and bottom
// insets of each overlay in that order and leaves out only a visible overlay.
func TestAViewOverlaySendsItsInsetsAndVisibilityToTheNativeMask(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	implementation{}.NativeView(window)
	host := testSurface(t, window)
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	implementation{}.SetSurfaceBounds(windowPointer(host), 0, 0, 400/scale, 300/scale)
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	testChild(t, host, wsChildShown, 0, 0, 400, 300)
	overlays := []platform.DOMOverlay{
		{Left: 10 / scale, Top: 20 / scale, Right: 30 / scale, Bottom: 40 / scale, Visible: true},
		{Left: 0, Top: 0, Right: 0, Bottom: 0, Visible: false},
	}
	if err := (implementation{}).SetSurfaceOverlays(windowPointer(host), overlays); err != nil {
		t.Fatal(err)
	}
	region, _, err := procCreateRectRgn.Call(0, 0, 0, 0)
	if region == 0 {
		t.Fatalf("a region was not created: %v", err)
	}
	defer procDeleteObject.Call(region)
	procGetWindowRgn.Call(host, region)
	// The visible overlay leaves out the pixels from (10, 20) to (369, 259); the hidden overlay over the whole host leaves out none.
	for _, point := range []struct {
		x, y int32
		in   bool
	}{
		{10, 20, false}, {369, 259, false}, {9, 20, true}, {10, 19, true}, {370, 259, true}, {369, 260, true}, {0, 0, true}, {399, 299, true},
	} {
		inside, _, _ := procPtInRegion.Call(region, uintptr(point.x), uintptr(point.y))
		if (inside != 0) != point.in {
			t.Errorf("the pixel (%d, %d) of the host is in its region: %v, want %v", point.x, point.y, inside != 0, point.in)
		}
	}
}
