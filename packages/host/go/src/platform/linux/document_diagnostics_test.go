//go:build linux && diagnostics

package linux

import (
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The viewport marker answers the color and the width that the library writes, and the error text of the library is the error of
// the host, which the host frees.
// contract: platform.linux.viewport-marker-answers-the-library
func TestTheViewportMarkerAnswersTheLibraryOutputsAndItsError(t *testing.T) {
	saved, savedFree := mainSpDocumentViewportMarker, free
	t.Cleanup(func() { mainSpDocumentViewportMarker, free = saved, savedFree })
	freed := 0
	free = func(unsafe.Pointer) { freed++ }
	document := unsafe.Pointer(new(byte))
	var asked unsafe.Pointer
	var askedEnabled bool
	mainSpDocumentViewportMarker = func(given unsafe.Pointer, enabled bool, rgb *uint8, width *float64, failure **byte) bool {
		asked, askedEnabled = given, enabled
		copy(unsafe.Slice(rgb, 3), []uint8{0, 255, 255})
		*width = 2
		return true
	}
	color, width, err := (implementation{}).SetDocumentViewportMarker(document, true)
	if err != nil || color != [3]uint8{0, 255, 255} || width != 2 || asked != document || !askedEnabled {
		t.Fatalf("the marker answered %v, %v, %v for %p enabled %v", color, width, err, asked, askedEnabled)
	}
	mainSpDocumentViewportMarker = func(_ unsafe.Pointer, _ bool, _ *uint8, _ *float64, failure **byte) bool {
		*failure = text("the document view is closed")
		return false
	}
	if _, _, err := (implementation{}).SetDocumentViewportMarker(document, true); err == nil ||
		!strings.Contains(err.Error(), "the document view is closed") || freed != 1 {
		t.Fatalf("a refused marker answered %v and freed its error text %d times", err, freed)
	}
	mainSpDocumentViewportMarker = func(unsafe.Pointer, bool, *uint8, *float64, **byte) bool { return false }
	if _, _, err := (implementation{}).SetDocumentViewportMarker(document, true); err == nil {
		t.Fatal("a marker that failed without a reason answered no error")
	}
}

// A covered drawing that the library refuses is an error of the host, and one that it applies is no error.
// contract: platform.linux.refused-covered-drawing-is-an-error
func TestACoveredDrawingThatTheLibraryRefusesIsAnError(t *testing.T) {
	saved := mainSpDocumentDrawCovered
	t.Cleanup(func() { mainSpDocumentDrawCovered = saved })
	var asked uintptr
	mainSpDocumentDrawCovered = func(window uintptr, draw bool) bool { asked = window; return false }
	if err := (implementation{}).DrawDocumentsCovered(platform.Window(7), true); err == nil || asked != 7 {
		t.Fatalf("a refused covered drawing answered %v for window %d", err, asked)
	}
	mainSpDocumentDrawCovered = func(uintptr, bool) bool { return true }
	if err := (implementation{}).DrawDocumentsCovered(platform.Window(7), false); err != nil {
		t.Fatalf("an applied covered drawing answered %v", err)
	}
}
