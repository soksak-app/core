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

	topLayerViewAdopt    func(window uintptr, view unsafe.Pointer) int32
	topLayerViewSetItems func(view unsafe.Pointer, items *float64, count uint64)
	topLayerViewRemove   func(view unsafe.Pointer)
)

func init() {
	bind("shapeCreate", &shapeCreate)
	bind("shapeSetFrame", &shapeSetFrame)
	bind("shapeSetStyle", &shapeSetStyle)
	bind("surfaceRaise", &surfaceRaise)
	bind("shapeDestroy", &shapeDestroy)
	bind("topLayerViewAdopt", &topLayerViewAdopt)
	bind("topLayerViewSetItems", &topLayerViewSetItems)
	bind("topLayerViewRemove", &topLayerViewRemove)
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

// CreateTopLayer refuses: the top layer of a page host is its layer web view, which AdoptTopLayer takes
// (docs/spec/native-surfaces.md#top-layer).
func (implementation) CreateTopLayer(platform.Window) (unsafe.Pointer, error) {
	return nil, platform.ErrNoTopLayer
}

// DrawsPageTopLayer answers true: the layer web view lies in the window composition above the surface hosts, and its input
// region is the region of its items.
func (implementation) DrawsPageTopLayer() bool { return true }

// AdoptTopLayer raises the layer web view above the views of the composition and gives it an empty input region; the view is the
// handle of the layer.
func (implementation) AdoptTopLayer(window platform.Window, view unsafe.Pointer) (unsafe.Pointer, error) {
	if topLayerViewAdopt(uintptr(window), view) == 0 {
		return nil, errors.New("the window refused the view of the top layer; the application log holds the reason")
	}
	return view, nil
}

// SetTopLayerItems sets the input region of the view to its items.
func (implementation) SetTopLayerItems(layer unsafe.Pointer, items []platform.TopLayerItem) {
	values := make([]float64, 0, 5*len(items))
	for _, item := range items {
		values = append(values, item.X, item.Y, item.W, item.H, item.Radius)
	}
	var data *float64
	if len(values) > 0 {
		data = &values[0]
	}
	topLayerViewSetItems(layer, data, uint64(len(items)))
}

// TopLayerBlended answers true: the windows of a native web view have a transparent background (viewRealized of
// webview_geometry.c), so GDK composites the view over the views below it.
func (implementation) TopLayerBlended(unsafe.Pointer) bool { return true }

// DestroyTopLayer takes the input region away before the host closes the view.
func (implementation) DestroyTopLayer(layer unsafe.Pointer) { topLayerViewRemove(layer) }
