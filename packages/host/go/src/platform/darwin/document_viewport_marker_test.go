//go:build darwin && diagnostics

package darwin

// The viewport marker of the document regions of the Go module against the answers of the native library, which draws the marker on
// the main thread that a test of this package does not run.

import (
	"math"
	"testing"
	"unsafe"
)

// The viewport marker answers the color and the width of its border that the library writes, the refusal of the library, and a
// failure for a refusal without a reason or a border without a positive finite width.
// contract: platform.darwin.viewport-marker-answers-the-library
func TestTheViewportMarkerAnswersTheLibrary(t *testing.T) {
	saved := diagnosticNative
	t.Cleanup(func() { diagnosticNative = saved })
	reason, changed, width := "", true, 2.0
	diagnosticNative.MainSpDocumentViewportMarker = func(_ unsafe.Pointer, _ bool, rgb *uint8, border *float64, failure **byte) bool {
		color := unsafe.Slice(rgb, 3)
		color[0], color[1], color[2] = 0, 255, 255
		*border = width
		if reason != "" {
			*failure = native.CString(reason)
		}
		return changed
	}
	host := implementation{}
	document := unsafe.Pointer(new(byte))
	if color, border, err := host.SetDocumentViewportMarker(document, true); err != nil || color != [3]uint8{0, 255, 255} || border != 2 {
		t.Errorf("a drawn marker answered %v, %v and %v", color, border, err)
	}
	reason, changed = "the document view is closed", false
	if _, _, err := host.SetDocumentViewportMarker(document, true); err == nil ||
		err.Error() != "document viewport marker failed: the document view is closed" {
		t.Errorf("a refused marker answered %v", err)
	}
	reason = ""
	if _, _, err := host.SetDocumentViewportMarker(document, true); err == nil ||
		err.Error() != "document viewport marker failed without a native error" {
		t.Errorf("a marker refused without a reason answered %v", err)
	}
	changed = true
	for _, invalid := range []float64{0, -1, math.NaN()} {
		width = invalid
		if _, _, err := host.SetDocumentViewportMarker(document, true); err == nil ||
			err.Error() != "document viewport marker returned an invalid border width: "+formatWidth(invalid) {
			t.Errorf("a border of the width %v answered %v", invalid, err)
		}
	}
}

// formatWidth writes a width as the error of the module names it.
func formatWidth(width float64) string {
	if math.IsNaN(width) {
		return "NaN"
	}
	if width == 0 {
		return "0"
	}
	return "-1"
}
