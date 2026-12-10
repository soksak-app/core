//go:build darwin

package darwin

import (
	"errors"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

func (implementation) CreateShape(window platform.Window, x, y, w, h float64) (unsafe.Pointer, error) {
	shape := native.ShapeCreate(uintptr(window), float64(x), float64(y), float64(w), float64(h))
	if shape == nil {
		return nil, errors.New("the window has no content view for a shape")
	}
	return shape, nil
}

func (implementation) SetShapeFrame(shape unsafe.Pointer, x, y, w, h float64) {
	native.ShapeSetFrame(shape, float64(x), float64(y), float64(w), float64(h))
}

func (implementation) SetShapeStyle(shape unsafe.Pointer, radius, lineWidth float64, fill, line [4]float64) {
	native.ShapeSetStyle(shape, float64(radius), float64(lineWidth),
		float64(fill[0]), float64(fill[1]), float64(fill[2]), float64(fill[3]),
		float64(line[0]), float64(line[1]), float64(line[2]), float64(line[3]))
}

func (implementation) RaiseShape(shape unsafe.Pointer) { native.SurfaceRaise(shape) }

func (implementation) DestroyShape(shape unsafe.Pointer) { native.ShapeDestroy(shape) }

// CreateTopLayer refuses: the top layer of a page host is its layer web view, which AdoptTopLayer takes
// (docs/spec/native-surfaces.md#top-layer).
func (implementation) CreateTopLayer(platform.Window) (unsafe.Pointer, error) {
	return nil, platform.ErrNoTopLayer
}

// DrawsPageTopLayer answers true: the layer web view is adopted above the composition (top_view.h).
func (implementation) DrawsPageTopLayer() bool { return true }

// AdoptTopLayer adopts the layer web view of the window; the view is the handle of the layer.
func (implementation) AdoptTopLayer(window platform.Window, view unsafe.Pointer) (unsafe.Pointer, error) {
	if native.TopLayerViewAdopt(uintptr(window), view) == 0 {
		return nil, errors.New("the window refused the view of the top layer; the application log holds the reason")
	}
	return view, nil
}

// SetTopLayerItems gives the view its items, five numbers each, which its hit test takes.
func (implementation) SetTopLayerItems(layer unsafe.Pointer, items []platform.TopLayerItem) {
	values := topLayerValues(items)
	var data *float64
	if len(values) > 0 {
		data = &values[0]
	}
	native.TopLayerViewSetItems(layer, data, uint64(len(items)))
}

// TopLayerBlended answers true: the transparent web view is composited over the views below it.
func (implementation) TopLayerBlended(unsafe.Pointer) bool { return true }

// DestroyTopLayer takes the hit rule away from the view before the host closes it.
func (implementation) DestroyTopLayer(layer unsafe.Pointer) { native.TopLayerViewRemove(layer) }

// topLayerValues is x, y, width, height and radius of each item.
func topLayerValues(items []platform.TopLayerItem) []float64 {
	values := make([]float64, 0, 5*len(items))
	for _, item := range items {
		values = append(values, item.X, item.Y, item.W, item.H, item.Radius)
	}
	return values
}
