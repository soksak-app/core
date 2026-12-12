//go:build windows

package windows

import (
	"math"
	"slices"
	"testing"
)

// The frame of the host of a layer (surface_shadow.go): the host of layer 20 cuts its corners and carries a shadow host directly below
// it, which follows its frame, its showing and its end (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host
func TestALayerHostHasRoundedCornersAndAShadowHostBelowIt(t *testing.T) {
	holdDesktop(t)
	window := topLevelWindow(t)
	view := handleOf(implementation{}.NativeView(window))
	host := testSurface(t, window)
	if err := (implementation{}).SetSurfaceLayer(windowPointer(host), 20); err != nil {
		t.Fatal(err)
	}
	children := childrenFromTop(view)
	at := slices.Index(children, host)
	if at < 0 || at+1 >= len(children) || windowClassName(t, children[at+1]) != surfaceShadowClass {
		t.Fatalf("the children from the top are %#x, want a shadow host directly below the host %#x", children, host)
	}
	shadow := children[at+1]
	if style, _, _ := procGetWindowLongPtrW.Call(shadow, gwlExStyle); style&(wsExLayered|wsExTransparent) != wsExLayered|wsExTransparent {
		t.Fatalf("the shadow host has the extended style %#x, want a layered window that takes no input", style)
	}
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	scale := float64(dpi) / 96
	implementation{}.SetSurfaceBounds(windowPointer(host), 100, 80, 200, 120)
	frame, err := windowRect(host)
	if err != nil {
		t.Fatal(err)
	}
	got, err := windowRect(shadow)
	if err != nil {
		t.Fatal(err)
	}
	pixels := func(points float64) int32 { return int32(math.Round(points * scale)) }
	want := rect{frame.left - pixels(40), frame.top - pixels(26), frame.right + pixels(40), frame.bottom + pixels(54)}
	if got != want {
		t.Fatalf("the shadow host lies at %+v, want the frame of its host widened by 40, 26 and 54 points %+v", got, want)
	}
	testChild(t, host, wsChildShown, 0, 0, frame.right-frame.left, frame.bottom-frame.top)
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), false)
	if !isShown(shadow) {
		t.Fatal("the shadow host does not show with its host")
	}
	if kind, _ := regionOf(t, host); kind != complexRegion {
		t.Fatalf("the region of the host of layer 20 is of kind %d, want the rounded rectangle of kind %d", kind, complexRegion)
	}
	implementation{}.SetSurfaceHiddenHandle(windowPointer(host), true)
	if isShown(shadow) {
		t.Fatal("the shadow host shows while its host is hidden")
	}
	if err := (implementation{}).SetSurfaceLayer(windowPointer(host), 10); err != nil {
		t.Fatal(err)
	}
	if exists, _, _ := procIsWindow.Call(shadow); exists != 0 {
		t.Fatal("a host that left layer 20 kept its shadow host")
	}
	if err := (implementation{}).SetSurfaceLayer(windowPointer(host), 20); err != nil {
		t.Fatal(err)
	}
	children = childrenFromTop(view)
	shadow = children[slices.Index(children, host)+1]
	procDestroyWindow.Call(host)
	if exists, _, _ := procIsWindow.Call(shadow); exists != 0 {
		t.Fatal("the close of a layer host kept its shadow host")
	}
}
