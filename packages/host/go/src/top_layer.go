// The top layer of a window above its surface hosts (docs/spec/native-surfaces.md#top-layer).

package host

import (
	"fmt"
	"math"
)

// TopLayerItem is an item of the member topLayer of a layout request: the bounds of one drawn object of the top layer, in the
// coordinates of the surface rectangles, with the corner radius of the object in points.
type TopLayerItem struct {
	ID     string  `json:"id"`
	Rect   Rect    `json:"rect"`
	Radius float64 `json:"radius"`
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

// topLayerHit tells whether the point (x, y) of the window goes to the top layer: whether it lies inside one of the items.
func topLayerHit(items []TopLayerItem, x, y float64) bool {
	for _, item := range items {
		if topLayerItemHolds(item, x, y) {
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
