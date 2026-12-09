//go:build linux

package linux

// The shapes drawn over a surface (host_api_shapes.h). A shape is a widget that cairo draws in a layer of the window composition
// above the surface hosts; its frame is in the coordinates of the page of the main web view, from its top left.

import (
	"errors"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	shapeCreate   func(window uintptr, x, y, w, h float64) unsafe.Pointer
	shapeSetFrame func(shape unsafe.Pointer, x, y, w, h float64)
	shapeSetStyle func(shape unsafe.Pointer, radius, lineWidth, fr, fg, fb, fa, lr, lg, lb, la float64)
	surfaceRaise  func(shape unsafe.Pointer)
	shapeDestroy  func(shape unsafe.Pointer)
)

func init() {
	bind("shapeCreate", &shapeCreate)
	bind("shapeSetFrame", &shapeSetFrame)
	bind("shapeSetStyle", &shapeSetStyle)
	bind("surfaceRaise", &surfaceRaise)
	bind("shapeDestroy", &shapeDestroy)
}

// CreateShape adds a shape to the window composition of window. The library writes the reason of a refusal to the application
// log.
func (implementation) CreateShape(window platform.Window, x, y, w, h float64) (unsafe.Pointer, error) {
	shape := shapeCreate(uintptr(window), x, y, w, h)
	if shape == nil {
		return nil, errors.New("the window has no registered main web view and no native view for a shape")
	}
	return shape, nil
}

// SetShapeFrame places shape.
func (implementation) SetShapeFrame(shape unsafe.Pointer, x, y, w, h float64) {
	shapeSetFrame(shape, x, y, w, h)
}

// SetShapeStyle sets the corner radius, line width, fill color and line color of shape.
func (implementation) SetShapeStyle(shape unsafe.Pointer, radius, lineWidth float64, fill, line [4]float64) {
	shapeSetStyle(shape, radius, lineWidth, fill[0], fill[1], fill[2], fill[3], line[0], line[1], line[2], line[3])
}

// RaiseShape raises shape above the other shapes of its window.
func (implementation) RaiseShape(shape unsafe.Pointer) { surfaceRaise(shape) }

// DestroyShape removes shape.
func (implementation) DestroyShape(shape unsafe.Pointer) { shapeDestroy(shape) }

// CreateTopLayer refuses: the native top layer of this platform comes with the core web view of the top layer
// (docs/spec/native-surfaces.md#top-layer), so a workbench sends no topLayer here yet.
func (implementation) CreateTopLayer(platform.Window) (unsafe.Pointer, error) {
	return nil, platform.ErrNoTopLayer
}

// SetTopLayerItems, TopLayerBlended and DestroyTopLayer take only a layer that CreateTopLayer returned, which it returns none of.
func (implementation) SetTopLayerItems(unsafe.Pointer, []platform.TopLayerItem) {}

func (implementation) TopLayerBlended(unsafe.Pointer) bool { return false }

func (implementation) DestroyTopLayer(unsafe.Pointer) {}
