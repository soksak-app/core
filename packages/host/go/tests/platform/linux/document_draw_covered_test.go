//go:build linux && diagnostics

package linux

// The covered drawing of the document regions, a diagnostic operation of the Linux module
// (src/platform/linux/document_draw_covered.go), against the shared native library and a real GTK window on the X server.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// coveredDrawing is the covered drawing of the document regions that the Linux module provides in a diagnostic build.
type coveredDrawing interface {
	DrawDocumentsCovered(window platform.Window, draw bool) error
}

// documentsCovered returns the covered drawing of the document regions of the host.
func documentsCovered(t *testing.T) coveredDrawing {
	t.Helper()
	system := current(t)
	operations, ok := system.(coveredDrawing)
	if !ok {
		t.Fatalf("the platform %T has no covered drawing of the document regions", system)
	}
	return operations
}

// The covered drawing of the document regions of a window that the library applies is no error, and one that it refuses, for a
// handle that names no window or for the handle 0, is an error.
// contract: platform.linux.refused-covered-drawing-is-an-error
func TestACoveredDrawingIsAppliedToAWindowAndRefusedWithoutOne(t *testing.T) {
	operations := documentsCovered(t)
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
