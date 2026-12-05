//go:build diagnostics

package host

import (
	"errors"
	"testing"
)

// Each result of the viewport marker is counted; while the fault point names fail a successful marker fails, and an error of the
// marker stays its own error (docs/operations/examples.md#test-kinds).
// contract: diagnostics.fault.viewport-marker-counts-and-fails-where-the-point-names-it
func TestTheViewportMarkerResultIsCountedAndFailsWhereTheFaultPointNamesIt(t *testing.T) {
	before := viewportMarkerCalls.Load()
	t.Setenv(faultViewportMarker, "")
	if err := viewportMarkerResult(nil); err != nil {
		t.Fatalf("a marker without the fault point failed with %v", err)
	}
	t.Setenv(faultViewportMarker, "fail")
	if err := viewportMarkerResult(nil); err == nil || err.Error() != "native marker failed" {
		t.Fatalf("a marker under the fault point answered %v, want native marker failed", err)
	}
	own := errors.New("the window has no document")
	if err := viewportMarkerResult(own); err != own {
		t.Fatalf("a failed marker answered %v, want its own error", err)
	}
	if calls := viewportMarkerCalls.Load() - before; calls != 3 {
		t.Fatalf("the results counted %d calls, want 3", calls)
	}
}
