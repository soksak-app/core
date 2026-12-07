package host

import (
	"math"
	"testing"
)

// The shapes of a window are checked before any is drawn: each needs an identifier of its own, finite geometry, a rectangle that is
// not empty, a radius and a line width that are finite numbers from 0, and colors of sRGB channels from 0 to 255 with an opacity
// from 0 to 1; a window without a main page takes no shape.
// contract: surfaces.shapes.are-checked-before-drawing
func TestTheShapesAreCheckedBeforeDrawing(t *testing.T) {
	shape := func(id string, change func(*ShapeRequest)) ShapeRequest {
		request := ShapeRequest{ID: id, Rect: Rect{X: 1, Y: 2, W: 30, H: 40}, Radius: 4, LineWidth: 1, Fill: [4]float64{255, 0, 0, 1}, Line: [4]float64{0, 0, 0, 0.5}}
		if change != nil {
			change(&request)
		}
		return request
	}
	if err := checkShapes(true, []ShapeRequest{shape("a", nil), shape("b", nil)}); err != nil {
		t.Fatalf("two valid shapes answered %v", err)
	}
	for _, step := range []struct {
		shapes []ShapeRequest
		want   string
	}{
		{[]ShapeRequest{shape("", nil)}, `shape "" is empty or repeated`},
		{[]ShapeRequest{shape("a", nil), shape("a", nil)}, `shape "a" is empty or repeated`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.Rect.X = math.NaN() })}, `shape "a" geometry must contain finite numbers`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.Rect.W = 0 })}, `shape "a" rectangle is empty`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.Radius = -1 })}, `shape "a" radius -1 is not a finite number from 0`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.LineWidth = -2.5 })}, `shape "a" line width -2.5 is not a finite number from 0`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.Fill = [4]float64{255, 0, 0, 2} })}, `shape "a" fill [255 0 0 2] is not an sRGB color`},
		{[]ShapeRequest{shape("a", func(s *ShapeRequest) { s.Line = [4]float64{256, 0.5, 0, 1} })}, `shape "a" line [256 0.5 0 1] is not an sRGB color`},
	} {
		if err := checkShapes(true, step.shapes); err == nil || err.Error() != step.want {
			t.Errorf("the shapes %+v answered %v, want %q", step.shapes, err, step.want)
		}
	}
	if err := checkShapes(false, []ShapeRequest{shape("a", nil)}); err == nil || err.Error() != "a window without a main page draws its shapes in native UI and takes no shape" {
		t.Errorf("a shape of a window without a main page answered %v", err)
	}
}
