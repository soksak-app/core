// The top layer of a window above its surface hosts (docs/spec/native-surfaces.md#top-layer).

package host

import (
	"fmt"
	"math"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// TopLayerItem is an item of the member topLayer of a layout request: the bounds of one drawn object of the top layer, in the
// coordinates of the surface rectangles, with the corner radius of the object in points. Its draw area is that shape; its input
// area is the same shape unless Input is false, so an item of no input is drawn and takes no point.
type TopLayerItem struct {
	ID     string  `json:"id"`
	Rect   Rect    `json:"rect"`
	Radius float64 `json:"radius"`
	// Input is false for an item of no input and nil or true for an item that takes input; the status writes it only when false.
	Input *bool `json:"input,omitempty"`
}

// takesInput tells whether the input area of the item is its shape.
func (item TopLayerItem) takesInput() bool {
	// default: an item without input takes input, as every item did before items of no input.
	return item.Input == nil || *item.Input
}

// checkTopLayer refuses the items of a layout request before its transaction begins: an id that is empty or repeated, a rectangle
// that is not finite or is empty, and a radius that is negative or not finite. The Rust host refuses them with the same texts
// (docs/spec/cases/top-layer.json).
func checkTopLayer(items []TopLayerItem) error {
	seen := map[string]bool{}
	for _, item := range items {
		id := item.ID
		if id == "" || seen[id] {
			return fmt.Errorf("top layer item %q is empty or repeated", id)
		}
		seen[id] = true
		r := item.Rect
		for _, value := range []float64{r.X, r.Y, r.W, r.H} {
			if math.IsNaN(value) || math.IsInf(value, 0) {
				return fmt.Errorf("top layer item %q geometry must contain finite numbers", id)
			}
		}
		if r.W <= 0 || r.H <= 0 {
			return fmt.Errorf("top layer item %q rectangle is empty", id)
		}
		if math.IsNaN(item.Radius) || math.IsInf(item.Radius, 0) || item.Radius < 0 {
			return fmt.Errorf("top layer item %q radius %v is not a finite number from 0", id, item.Radius)
		}
	}
	return nil
}

// topLayerHit tells whether the point (x, y) of the window goes to the top layer: whether it lies inside the input area of one of
// the items.
func topLayerHit(items []TopLayerItem, x, y float64) bool {
	for _, item := range items {
		if item.takesInput() && topLayerItemHolds(item, x, y) {
			return true
		}
	}
	return false
}

// topLayerItemHolds tells whether the point lies inside the item: in its rectangle, with the left and top edges inside and the
// right and bottom edges outside, and, in a corner square whose side is the radius limited to half the shorter side, within the
// radius of the centre of that corner.
func topLayerItemHolds(item TopLayerItem, x, y float64) bool {
	r := item.Rect
	if x < r.X || y < r.Y || x >= r.X+r.W || y >= r.Y+r.H {
		return false
	}
	radius := math.Min(item.Radius, math.Min(r.W, r.H)/2)
	var cx, cy float64
	switch {
	case x < r.X+radius:
		cx = r.X + radius
	case x >= r.X+r.W-radius:
		cx = r.X + r.W - radius
	default:
		return true
	}
	switch {
	case y < r.Y+radius:
		cy = r.Y + radius
	case y >= r.Y+r.H-radius:
		cy = r.Y + r.H - radius
	default:
		return true
	}
	dx, dy := x-cx, y-cy
	return dx*dx+dy*dy <= radius*radius
}

// topLayerState is the top layer of a window: whether it exists and the items of the last applied request, which the facts of the
// window and the hit test read. Handle it only on the main thread.
type topLayerState struct {
	exists bool
	items  []TopLayerItem
}

// apply takes the items of a checked request and tells whether the request creates the top layer: the first request that holds an
// item creates it, and the window keeps it, empty when a request holds none, until it closes.
func (s *topLayerState) apply(items []TopLayerItem) bool {
	creates := !s.exists && len(items) > 0
	s.exists = s.exists || creates
	s.items = append(s.items[:0], items...)
	return creates
}

// WindowTopLayer is the member topLayer of the status of a window: the items of the last applied request and whether the system
// shows the alpha of the layer (docs/spec/exposure.md#methods).
type WindowTopLayer struct {
	Items   []TopLayerItem `json:"items"`
	Blended bool           `json:"blended"`
}

// applyTopLayer applies the checked items of a request to the top layer of window on the UI thread, inside the layout transaction:
// the request that creates the top layer creates the native layer, and once the layer exists every request gives it its items, an
// empty list included. A refused creation is the error of the transaction and leaves no top layer.
func (s *Surfaces) applyTopLayer(window platform.Window, items []TopLayerItem) error {
	if !s.topLayer.exists && len(items) > 0 {
		s.mu.Lock()
		page := s.pageLayer.layer
		s.mu.Unlock()
		switch {
		case page != nil:
			// The layer of a page host is its layer web view, which the platform adopted at its creation.
			s.topLayerHandle = page
		case system.DrawsPageTopLayer():
			return fmt.Errorf("top layer: the top layer document is not drawn")
		default:
			layer, err := system.CreateTopLayer(window)
			if err != nil {
				return fmt.Errorf("top layer: %w", err)
			}
			s.topLayerHandle = layer
		}
	}
	s.topLayer.apply(items)
	if s.topLayer.exists {
		system.SetTopLayerItems(s.topLayerHandle, platformTopLayerItems(items))
	}
	return nil
}

// closeTopLayer removes the native layer of a closed window once; a window without a top layer has nothing to remove.
func (s *Surfaces) closeTopLayer() {
	if !s.topLayer.exists {
		return
	}
	system.DestroyTopLayer(s.topLayerHandle)
	s.topLayer = topLayerState{}
	s.topLayerHandle = nil
}

// TopLayerFrontend is a frontend whose workbench draws its top layer in its own surface and states it, as the mygo workbench does
// with the covers of its native view elements (docs/spec/native-surfaces.md#top-layer).
type TopLayerFrontend interface {
	// TopLayer is the top layer of the window, nil before it exists. Call it on the UI thread.
	TopLayer() *WindowTopLayer
}

// topLayerStatus is the member topLayer of the status of the window, read on the UI thread: the top layer that the frontend states
// when it states its own, and otherwise that of the host, nil before it exists.
func (s *Surfaces) topLayerStatus() *WindowTopLayer {
	if own, ok := s.window.(TopLayerFrontend); ok {
		return own.TopLayer()
	}
	if !s.topLayer.exists {
		return nil
	}
	return &WindowTopLayer{Items: append([]TopLayerItem{}, s.topLayer.items...), Blended: system.TopLayerBlended(s.topLayerHandle)}
}

// platformTopLayerItems converts the items of a request that take input to the items of the platform, the input area of the layer
// that its hit test or its input region takes; the layer web view draws every item itself.
func platformTopLayerItems(items []TopLayerItem) []platform.TopLayerItem {
	out := make([]platform.TopLayerItem, 0, len(items))
	for _, item := range items {
		if !item.takesInput() {
			continue
		}
		out = append(out, platform.TopLayerItem{X: item.Rect.X, Y: item.Rect.Y, W: item.Rect.W, H: item.Rect.H, Radius: item.Radius})
	}
	return out
}

// topLayerOwner is the answer of host.hit for the point (x, y) of a window whose top layer holds items: the workbench of the top
// layer for a point that goes to it, and nil for every other point, which answers as without the top layer.
func topLayerOwner(items []TopLayerItem, x, y float64) map[string]any {
	if !topLayerHit(items, x, y) {
		return nil
	}
	return map[string]any{"kind": "workbench", "topLayer": true}
}
