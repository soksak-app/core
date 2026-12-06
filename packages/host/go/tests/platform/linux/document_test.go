//go:build linux && diagnostics

package linux

// The diagnostic operations of the document regions of the Linux module, which document_draw_covered_test.go and
// document_viewport_marker_test.go test against the shared native library and a real GTK window on the X server.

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
