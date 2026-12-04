//go:build linux

package linux

import (
	"strings"
	"testing"
	"unsafe"
)

// Linux has no lease mode, so a region with a receiver of released frames is refused before the library, and a region that the
// library refuses is an error of the host and not a nil handle.
func TestARegionInTheLeaseModeAndARefusedRegionAreErrors(t *testing.T) {
	saved := imageCreate
	t.Cleanup(func() { imageCreate = saved })
	called := false
	imageCreate = func(unsafe.Pointer, string, uintptr, uintptr) unsafe.Pointer {
		called = true
		return nil
	}
	surface := unsafe.Pointer(new(byte))
	_, err := (implementation{}).CreateImage(surface, "leased", func(string) {}, func(uint64, uint64, int) {})
	if err == nil || !strings.Contains(err.Error(), "lease") || called {
		t.Fatalf("a region in the lease mode answered %v and reached the library %t, want the lease refusal before it", err, called)
	}
	if image, err := (implementation{}).CreateImage(surface, "screen", func(string) {}, nil); err == nil {
		t.Fatalf("a refused region answered %p without an error", image)
	}
}

// The events of a region reach its receiver until the region closes, and a presentation that the library refuses carries the
// reason of the library without a nonce, because a memfd token has none.
func TestARegionGivesItsEventsAndTheReasonOfARefusedFrame(t *testing.T) {
	savedCreate, savedPresent, savedError, savedClose := imageCreate, mainSpRegionPresent, mainSpRegionLastError, mainSpRegionClose
	savedCopy, savedFree := strdup, free
	t.Cleanup(func() {
		imageCreate, mainSpRegionPresent, mainSpRegionLastError, mainSpRegionClose = savedCreate, savedPresent, savedError, savedClose
		strdup, free = savedCopy, savedFree
	})
	region := unsafe.Pointer(new(byte))
	var context uintptr
	imageCreate = func(_ unsafe.Pointer, _ string, given, lease uintptr) unsafe.Pointer {
		if lease != 0 {
			t.Fatalf("the library received the lease %d, want none", lease)
		}
		context = given
		return region
	}
	var nonces []*byte
	mainSpRegionPresent = func(_ unsafe.Pointer, _ uint32, nonce *byte, _, _, _ float64, _, _ uint64, _ int32) bool {
		nonces = append(nonces, nonce)
		return false
	}
	mainSpRegionLastError = func(unsafe.Pointer) *byte { return text("size") }
	free = func(unsafe.Pointer) {}
	mainSpRegionClose = func(unsafe.Pointer) {}
	var events []string
	image, err := (implementation{}).CreateImage(unsafe.Pointer(new(byte)), "screen", func(json string) { events = append(events, json) }, nil)
	if err != nil {
		t.Fatal(err)
	}
	imageChanged(context, text(`{"reason":"size"}`))
	if len(events) != 1 || events[0] != `{"reason":"size"}` {
		t.Fatalf("the receiver got %q, want the event of the region", events)
	}
	err = (implementation{}).PresentImage(image, 7, [16]byte{1}, 10, 10, 1, 1, 2, 3)
	if err == nil || err.Error() != "size" || len(nonces) != 1 || nonces[0] != nil {
		t.Fatalf("the refused frame answered %v with the nonces %v, want the reason size without a nonce", err, nonces)
	}
	(implementation{}).CloseImage(image)
	if _, open := images[image]; open {
		t.Fatal("the closed region keeps its receiver")
	}
}
