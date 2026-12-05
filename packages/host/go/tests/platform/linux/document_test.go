//go:build linux && diagnostics

package linux

// The diagnostic operations of the document regions of the Linux module (src/platform/linux/document_draw_covered.go,
// src/platform/linux/document_viewport_marker.go) against the shared native library and a real GTK window on the X server.

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// documentDiagnostics are the diagnostic operations of the document regions that the Linux module provides in a diagnostic build.
type documentDiagnostics interface {
	DrawDocumentsCovered(window platform.Window, draw bool) error
	SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error)
}

// documents returns the diagnostic operations of the document regions of the host.
func documents(t *testing.T) documentDiagnostics {
	t.Helper()
	system := current(t)
	operations, ok := system.(documentDiagnostics)
	if !ok {
		t.Fatalf("the platform %T has no diagnostic operations of the document regions", system)
	}
	return operations
}

// The covered drawing of the document regions of a window that the library applies is no error, and one that it refuses, for a
// handle that names no window or for the handle 0, is an error.
// contract: platform.linux.refused-covered-drawing-is-an-error
func TestACoveredDrawingIsAppliedToAWindowAndRefusedWithoutOne(t *testing.T) {
	operations := documents(t)
	window := shownTestWindow(t, 40, 40)
	for _, draw := range []bool{true, false} {
		var err error
		onMainThread(func() { err = operations.DrawDocumentsCovered(platform.Window(window.window), draw) })
		if err != nil {
			t.Fatalf("the covered drawing %v of a window answered %v", draw, err)
		}
	}
	for _, refused := range []struct {
		handle uintptr
		name   string
	}{{window.fixed, "a widget that is no window"}, {0, "the handle 0"}} {
		var err error
		onMainThread(func() { err = operations.DrawDocumentsCovered(platform.Window(refused.handle), true) })
		if err == nil || err.Error() != "the covered drawing names no window: the application log states the reason" {
			t.Fatalf("the covered drawing of %s answered %v", refused.name, err)
		}
	}
}

// The viewport marker answers the color and the width of its border that the library writes, and a marker that the library refuses
// is an error with the text of the library: the start of a marker without a document view, and a marker of a handle that names no
// open document region.
// contract: platform.linux.viewport-marker-answers-the-library
func TestTheViewportMarkerAnswersTheLibrary(t *testing.T) {
	operations := documents(t)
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
		{"no document view", nil, "document viewport marker: the document view is required to enable the viewport marker"},
		{"a window", pointerOf(window.window), "document viewport marker: the document view is closed"},
	} {
		onMainThread(func() { _, _, err = operations.SetDocumentViewportMarker(refused.document, true) })
		if err == nil || err.Error() != refused.reason {
			t.Fatalf("the marker of %s answered %v, want the error %q", refused.name, err, refused.reason)
		}
	}
}
