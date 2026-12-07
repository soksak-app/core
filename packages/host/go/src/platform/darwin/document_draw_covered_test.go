//go:build darwin && diagnostics

package darwin

// The covered drawing of the document regions of the Go module against the answers of the native library, which changes the
// drawing of the regions on the main thread that a test of this package does not run.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The covered drawing passes the window and the change to the library and answers its refusal.
// contract: platform.darwin.covered-drawing-answers-the-library
func TestTheCoveredDrawingAnswersTheLibrary(t *testing.T) {
	saved := diagnosticNative
	t.Cleanup(func() { diagnosticNative = saved })
	var calls []bool
	diagnosticNative.MainSpDocumentDrawCovered = func(window uintptr, draw bool) bool {
		calls = append(calls, draw)
		return window != 0
	}
	if err := (implementation{}).DrawDocumentsCovered(platform.Window(5), true); err != nil {
		t.Errorf("an applied change answered %v", err)
	}
	err := (implementation{}).DrawDocumentsCovered(platform.Window(0), false)
	if err == nil || err.Error() != "a document region of the window cannot change its drawing while the window is occluded" {
		t.Errorf("a refused change answered %v", err)
	}
	if len(calls) != 2 || !calls[0] || calls[1] {
		t.Errorf("the library received the changes %v", calls)
	}
}
