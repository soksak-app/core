//go:build darwin

package darwin

// The image regions of the Go module against the answers of the native library. The library makes and changes the region views on
// the main thread, which a test of this package does not run, so the test replaces the bound functions with ones that record their
// calls and answer as the library answers, in texts that the library allocates, which the module frees.

import (
	"reflect"
	"testing"
	"unsafe"
)

// A region passes its events and the releases of its lease to the functions of its creation until its close, which also frees
// them; a refused creation frees them at once; the module answers the raster, the facts and the refusal of a presentation that
// the library answers; and a name with a NUL byte is refused before the library.
// contract: platform.darwin.image-regions-go-through-the-library
func TestAnImageRegionGoesThroughTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	region := new(byte)
	var calls []string
	var receiver, lease uintptr
	refuse := false
	native.ImageCreate = func(surface unsafe.Pointer, name *byte, events, released uintptr) unsafe.Pointer {
		calls = append(calls, "create "+native.GoString(name))
		if refuse {
			return nil
		}
		receiver, lease = events, released
		return unsafe.Pointer(region)
	}
	native.MainSpRegionPlace = func(_ unsafe.Pointer, left, top, right, bottom float64, visible bool) {
		if left != 1 || top != 2 || right != 3 || bottom != 4 || !visible {
			t.Errorf("the library placed the region at %v %v %v %v %v", left, top, right, bottom, visible)
		}
		calls = append(calls, "place")
	}
	native.MainSpRegionRaster = func(_ unsafe.Pointer, out *float64) bool {
		values := unsafe.Slice(out, 3)
		values[0], values[1], values[2] = 200, 100, 2
		return true
	}
	native.MainSpRegionFacts = func(unsafe.Pointer) *byte { return nil }
	presentReason := ""
	native.MainSpRegionPresent = func(_ unsafe.Pointer, token uint32, nonce *uint8, width, height, scale float64, generation, raster uint64,
		sequence int32) bool {
		calls = append(calls, "present")
		return token == 7
	}
	native.MainSpRegionLastError = func(unsafe.Pointer) *byte {
		if presentReason == "" {
			return nil
		}
		return native.CString(presentReason)
	}
	native.MainSpRegionText = func(_ unsafe.Pointer, text *byte) { calls = append(calls, "text "+native.GoString(text)) }
	native.MainSpRegionClose = func(unsafe.Pointer) { calls = append(calls, "close") }

	host := implementation{}
	surface := unsafe.Pointer(new(byte))
	if _, err := host.CreateImage(surface, "vi\x00ew", func(string) {}, nil); err == nil || err.Error() != "image region name contains a NUL byte" {
		t.Errorf("a name with a NUL byte answered %v", err)
	}
	var events []string
	var releases [][3]uint64
	image, err := host.CreateImage(surface, "view", func(event string) { events = append(events, event) },
		func(generation, raster uint64, sequence int) {
			releases = append(releases, [3]uint64{generation, raster, uint64(sequence)})
		})
	if err != nil || image != unsafe.Pointer(region) {
		t.Fatalf("a region answered %v and %v", image, err)
	}
	event := native.CString(`{"focus":true}`)
	goHost_image_changed(receiver, event)
	native.Free(unsafe.Pointer(event))
	goHost_image_released(lease, 3, 4, 5)
	if !reflect.DeepEqual(events, []string{`{"focus":true}`}) || !reflect.DeepEqual(releases, [][3]uint64{{3, 4, 5}}) {
		t.Errorf("the region delivered the events %q and the releases %v", events, releases)
	}
	host.PlaceImage(image, 1, 2, 3, 4, true)
	if width, height, scale, ok := host.RasterImage(image); width != 200 || height != 100 || scale != 2 || !ok {
		t.Errorf("the raster is %d %d %v %v", width, height, scale, ok)
	}
	if _, err := host.FactsImage(image); err == nil || err.Error() != "image facts are unavailable" {
		t.Errorf("facts that the library does not answer answered %v", err)
	}
	if err := host.PresentImage(image, 7, [16]byte{}, 4, 4, 1, 1, 1, 1); err != nil {
		t.Errorf("an accepted presentation answered %v", err)
	}
	if err := host.PresentImage(image, 8, [16]byte{}, 4, 4, 1, 1, 1, 1); err == nil ||
		err.Error() != "image presentation rejected without a native reason" {
		t.Errorf("a presentation refused without a reason answered %v", err)
	}
	presentReason = "the surface token does not exist"
	if err := host.PresentImage(image, 8, [16]byte{}, 4, 4, 1, 1, 1, 1); err == nil || err.Error() != presentReason {
		t.Errorf("a refused presentation answered %v", err)
	}
	host.TextImage(image, "typed")
	host.CloseImage(image)
	if len(images) != 0 || len(leases) != 0 {
		t.Errorf("the closed region keeps %d receivers and %d leases", len(images), len(leases))
	}
	refuse = true
	if _, err := host.CreateImage(surface, "refused", func(string) {}, func(uint64, uint64, int) {}); err == nil ||
		err.Error() != "cannot create an image region in this surface" {
		t.Errorf("a refused region answered %v", err)
	}
	if len(images) != 0 || len(leases) != 0 {
		t.Errorf("a refused region keeps %d receivers and %d leases", len(images), len(leases))
	}
	want := []string{"create view", "place", "present", "present", "present", "text typed", "close", "create refused"}
	if !reflect.DeepEqual(calls, want) {
		t.Errorf("the library received %q, want %q", calls, want)
	}
}
