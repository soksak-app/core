//go:build linux && diagnostics

package linux

// The viewport marker of the document regions, a diagnostic operation of the Linux module
// (src/platform/linux/document_viewport_marker.go), against the shared native library and a real GTK window on the X server.

import (
	"testing"
	"unsafe"
)

// viewportMarker is the viewport marker of the document regions that the Linux module provides in a diagnostic build.
type viewportMarker interface {
	SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error)
}

// documentsMarker returns the viewport marker of the document regions of the host.
func documentsMarker(t *testing.T) viewportMarker {
	t.Helper()
	system := current(t)
	operations, ok := system.(viewportMarker)
	if !ok {
		t.Fatalf("the platform %T has no viewport marker of the document regions", system)
	}
	return operations
}

// The viewport marker answers the color and the width of its border that the library writes, and a marker that the library refuses
// is an error with the text of the library: the start of a marker without a document view, and a marker of a handle that names no
// open document region.
// contract: platform.linux.viewport-marker-answers-the-library
func TestTheViewportMarkerAnswersTheLibrary(t *testing.T) {
	operations := documentsMarker(t)
	var (
		color [3]uint8
		width float64
		err   error
	)
	onMainThread(func() { color, width, err = operations.SetDocumentViewportMarker(nil, false) })
	if err != nil || color != [3]uint8{0, 255, 255} || width != 2 {
		t.Fatalf("the stop of the marker without a document view answered %v, %v, %v, want a cyan border of 2 points", color,
			width, err)
	}
	window := shownTestWindow(t, 40, 40)
	for _, refused := range []struct {
		name     string
		document unsafe.Pointer
		reason   string
	}{
		{"no document view", nil, "document viewport marker failed: the document view is required to enable the viewport marker"},
		{"a window", pointerOf(window.window), "document viewport marker failed: the document view is closed"},
	} {
		onMainThread(func() { _, _, err = operations.SetDocumentViewportMarker(refused.document, true) })
		if err == nil || err.Error() != refused.reason {
			t.Fatalf("the marker of %s answered %v, want the error %q", refused.name, err, refused.reason)
		}
	}
}
