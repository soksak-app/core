//go:build linux && diagnostics

package linux

// The diagnostic viewport marker is implemented by sp_document_viewport_marker in packages/native.

import (
	"errors"
	"fmt"
	"math"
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
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker failed: %s", goString(failure))
	}
	if !changed {
		return [3]uint8{}, 0, errors.New("document viewport marker failed without a native error")
	}
	// A border that the library reports without a positive finite width draws nothing that a reader can find.
	if math.IsNaN(borderWidth) || math.IsInf(borderWidth, 0) || borderWidth <= 0 {
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker returned an invalid border width: %v", borderWidth)
	}
	return rgb, borderWidth, nil
}
