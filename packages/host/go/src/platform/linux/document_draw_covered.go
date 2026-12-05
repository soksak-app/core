//go:build linux && diagnostics

package linux

// The covered drawing of the document regions of a window is implemented by sp_document_draw_covered in packages/native.

import (
	"errors"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var mainSpDocumentDrawCovered func(window uintptr, draw bool) bool

func init() {
	bind("main_sp_document_draw_covered", &mainSpDocumentDrawCovered)
}

// DrawDocumentsCovered makes the document regions of the window show their documents while the window is covered, or ends that
// (docs/spec/native-surfaces.md#document-regions). The library writes the reason of a refusal to the application log. Call it
// in a main-thread step.
func (implementation) DrawDocumentsCovered(window platform.Window, draw bool) error {
	if !mainSpDocumentDrawCovered(uintptr(window), draw) {
		return errors.New("the covered drawing names no window: the application log states the reason")
	}
	return nil
}
