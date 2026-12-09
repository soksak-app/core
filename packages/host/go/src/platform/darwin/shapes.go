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

// CreateTopLayer refuses: the native top layer of this platform comes with the core web view of the top layer
// (docs/spec/native-surfaces.md#top-layer), so a workbench sends no topLayer here yet.
func (implementation) CreateTopLayer(platform.Window) (unsafe.Pointer, error) {
	return nil, platform.ErrNoTopLayer
}

// SetTopLayerItems, TopLayerBlended and DestroyTopLayer take only a layer that CreateTopLayer returned, which it returns none of.
func (implementation) SetTopLayerItems(unsafe.Pointer, []platform.TopLayerItem) {}

func (implementation) TopLayerBlended(unsafe.Pointer) bool { return false }

func (implementation) DestroyTopLayer(unsafe.Pointer) {}
