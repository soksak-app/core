// The shapes drawn over the surface hosts (docs/spec/hosts.md#platform-interface).

package host

import (
	"fmt"
	"math"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// ShapeRequest is a shape of the layout request: a rounded rectangle with a fill and a line inside its edge, in the coordinates of the
// surface rectangles, with the colors as sRGB channels from 0 to 255 and the alpha from 0 to 1.
//
// A shape is a layer-backed view and not a web view. The fill and the line have alpha and are composited over the content of the surface.
// A web view cannot do this composition because WebKit draws an opaque background.
type ShapeRequest struct {
	ID        string     `json:"id"`
	Rect      Rect       `json:"rect"`
	Radius    float64    `json:"radius"`
	LineWidth float64    `json:"lineWidth"`
	Fill      [4]float64 `json:"fill"`
	Line      [4]float64 `json:"line"`
}

// shapeStyle is the style of a shape view: the corner radius, the line width and the fill and line colors in the range 0-1.
type shapeStyle struct {
	radius, lineWidth float64
	fill, line        [4]float64
}

// nativeShape is the layer-backed view drawn over a surface and the style that it shows. Handle it only on the main thread.
type nativeShape struct {
	handle unsafe.Pointer
	style  shapeStyle
}

func (v *nativeShape) destroy() { system.DestroyShape(v.handle) }

// checkShapes refuses the shapes of a layout request before its transaction begins: a repeated or empty id, a rectangle that is not
// finite or is empty, a radius or a line width that is negative or not finite, and a color channel outside its range. An empty
// rectangle is refused, not drawn as one pixel. A window without a main page draws its shapes in native UI, so it takes none.
func checkShapes(mainPage bool, shapes []ShapeRequest) error {
	if !mainPage && len(shapes) > 0 {
		return fmt.Errorf("a window without a main page draws its shapes in native UI and takes no shape")
	}
	seen := map[string]bool{}
	for _, shape := range shapes {
		id := shape.ID
		if id == "" || seen[id] {
			return fmt.Errorf("shape %q is empty or repeated", id)
		}
		seen[id] = true
		r := shape.Rect
		for _, value := range []float64{r.X, r.Y, r.W, r.H} {
			if math.IsNaN(value) || math.IsInf(value, 0) {
				return fmt.Errorf("shape %q geometry must contain finite numbers", id)
			}
		}
		if r.W <= 0 || r.H <= 0 {
			return fmt.Errorf("shape %q rectangle is empty", id)
		}
		for _, value := range []struct {
			name   string
			number float64
		}{{"radius", shape.Radius}, {"line width", shape.LineWidth}} {
			if math.IsNaN(value.number) || math.IsInf(value.number, 0) || value.number < 0 {
				return fmt.Errorf("shape %q %s %v is not a finite number from 0", id, value.name, value.number)
			}
		}
		for _, color := range []struct {
			name    string
			channel [4]float64
		}{{"fill", shape.Fill}, {"line", shape.Line}} {
			c := color.channel
			valid := c[3] >= 0 && c[3] <= 1
			for _, channel := range c[:3] {
				valid = valid && channel >= 0 && channel <= 255
			}
			if !valid {
				return fmt.Errorf("shape %q %s %v is not an sRGB color", id, color.name, c)
			}
		}
	}
	return nil
}

// applyShapes makes the shape views of window the shapes of the request on the main thread, inside the layout transaction: it removes
// each view that the request no longer holds, creates each shape that it adds, places and raises every shape and changes the style of a
// shape only when its style changes.
func (s *Surfaces) applyShapes(window platform.Window, shapes []ShapeRequest) error {
	kept := map[string]bool{}
	for _, shape := range shapes {
		kept[shape.ID] = true
	}
	for id, shape := range s.shapes {
		if !kept[id] {
			delete(s.shapes, id)
			shape.destroy()
		}
	}
	for _, req := range shapes {
		x, y, w, h := req.Rect.X, req.Rect.Y, req.Rect.W, req.Rect.H
		style := shapeStyle{radius: req.Radius, lineWidth: req.LineWidth, fill: srgba(req.Fill), line: srgba(req.Line)}
		shape := s.shapes[req.ID]
		restyle := shape == nil || shape.style != style
		if shape == nil {
			handle, err := system.CreateShape(window, x, y, w, h)
			if err != nil {
				return fmt.Errorf("shape %s: %w", req.ID, err)
			}
			shape = &nativeShape{handle: handle}
			s.shapes[req.ID] = shape
		} else {
			system.SetShapeFrame(shape.handle, x, y, w, h)
		}
		shape.style = style
		if restyle {
			system.SetShapeStyle(shape.handle, style.radius, style.lineWidth, style.fill, style.line)
		}
		system.RaiseShape(shape.handle)
	}
	return nil
}

// srgba converts the 0-255 channels of the request to the 0-1 range that the platform accepts. Alpha is already in that range.
func srgba(c [4]float64) [4]float64 {
	return [4]float64{c[0] / 255, c[1] / 255, c[2] / 255, c[3]}
}
