//go:build linux && diagnostics

package linux

// The diagnostic viewport marker is implemented by sp_document_viewport_marker in packages/native.

import (
	"errors"
	"fmt"
	"unsafe"
)

var mainSpDocumentViewportMarker func(document unsafe.Pointer, enabled bool, rgb *uint8, borderWidth *float64, failure **byte) bool

func init() {
	bind("main_sp_document_viewport_marker", &mainSpDocumentViewportMarker)
}

// SetDocumentViewportMarker starts or stops the cyan border that the web view of the document region draws inside its bounds.
// Call it in a main-thread step.
func (implementation) SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error) {
	var rgb [3]uint8
	var borderWidth float64
	var failure *byte
	changed := mainSpDocumentViewportMarker(document, enabled, &rgb[0], &borderWidth, &failure)
	if failure != nil {
		defer free(unsafe.Pointer(failure))
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker: %s", goString(failure))
	}
	if !changed {
		return [3]uint8{}, 0, errors.New("document viewport marker failed without a native reason")
	}
	return rgb, borderWidth, nil
}
