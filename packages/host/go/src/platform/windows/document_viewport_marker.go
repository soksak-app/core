//go:build windows && diagnostics

package windows

// The diagnostic viewport marker of the document regions on Windows (docs/spec/native-surfaces.md#document-regions-on-windows): a
// cover window of the region in its surface host above the window of its controller, whose window region is a cyan frame inside the
// bounds of the region. Call every function on the UI thread.

import (
	"errors"
	"fmt"
	"math"
	"sync"
	"unsafe"
)

// markerColor is the cyan of the marker, and markerWidth the width of its frame in device-independent pixels.
var markerColor = [3]uint8{0, 255, 255}

const markerWidth = 2

// registerRegionMarkerClass registers the class of the markers once.
var registerRegionMarkerClass = sync.OnceValue(func() error { return registerRegionCoverClass(regionMarkerClass) })

// SetDocumentViewportMarker starts or stops the cyan frame of the region. A repeated start keeps the one marker, and a stop of a
// region that is gone succeeds.
func (implementation) SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error) {
	region := documentRegionOf(document)
	if !enabled {
		if region != nil {
			if marker := region.coverOf(regionMarkerClass); marker != nil {
				region.uncover(marker)
			}
		}
		return markerColor, markerWidth, nil
	}
	if region == nil {
		return [3]uint8{}, 0, errors.New("document viewport marker failed: the marker names no document region")
	}
	if region.coverOf(regionMarkerClass) != nil {
		return markerColor, markerWidth, nil
	}
	if err := registerRegionMarkerClass(); err != nil {
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker failed: %w", err)
	}
	if _, err := region.cover(regionMarkerClass, markerFrame); err != nil {
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker failed: %w", err)
	}
	return markerColor, markerWidth, nil
}

// markerFrame paints the layered marker window of width × height pixels as a frame of markerWidth device-independent pixels, opaque
// cyan with transparent pixels inside it, and gives it the window region of that frame, which the system draws and hit tests.
func markerFrame(window uintptr, width, height int32) error {
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(window)
	if dpi == 0 {
		return fmt.Errorf("the marker %#x has no DPI", window)
	}
	border := int32(math.Round(markerWidth * float64(dpi) / 96))
	section, err := newDIBSection(width, height)
	if err != nil {
		return fmt.Errorf("the marker %#x: %w", window, err)
	}
	defer section.free()
	pixels := make([]uint32, int(width)*int(height))
	for y := range height {
		for x := range width {
			if x < border || y < border || x >= width-border || y >= height-border {
				pixels[int(y)*int(width)+int(x)] = 0xff<<24 | uint32(markerColor[0])<<16 | uint32(markerColor[1])<<8 | uint32(markerColor[2])
			}
		}
	}
	section.setPixels(pixels)
	if err := paintLayered(window, section); err != nil {
		return fmt.Errorf("the marker: %w", err)
	}
	frame, _, err := procCreateRectRgn.Call(0, 0, uintptr(width), uintptr(height))
	if frame == 0 {
		return fmt.Errorf("the region of the marker %#x: %w", window, err)
	}
	if width > 2*border && height > 2*border {
		inside, _, err := procCreateRectRgn.Call(uintptr(border), uintptr(border), uintptr(width-border), uintptr(height-border))
		if inside == 0 {
			// default: DeleteObject of a region that this function made frees it.
			procDeleteObject.Call(frame)
			return fmt.Errorf("the region of the marker %#x: %w", window, err)
		}
		// default: CombineRgn answers the kind of the region, ERROR (0) only for an invalid region, which these are not.
		procCombineRgn.Call(frame, frame, inside, rgnDiff)
		// default: DeleteObject of a region that this function made frees it.
		procDeleteObject.Call(inside)
	}
	// The system owns the region after a SetWindowRgn that succeeds.
	if set, _, err := procSetWindowRgn.Call(window, frame, 1); set == 0 {
		procDeleteObject.Call(frame)
		return fmt.Errorf("the window region of the marker %#x: %w", window, err)
	}
	return nil
}
