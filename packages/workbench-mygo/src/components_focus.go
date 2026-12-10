package workbench

import "github.com/egoist/mygo/ui"

// PartFocusLook is the one focus of a generated part (docs/spec/cases/part-focus.json): the edge, a line EdgeWidth wide around the
// box of the part, and the ring, Width wide outside the edge.
type PartFocusLook struct {
	Edge, Ring       ui.Color
	EdgeWidth, Width float32
}

// PartFocus returns the focus of a part in palette, the values of the focus of a settings field: the edge rail as wide as the line of
// the theme and the ring acc-soft set-focus-ring wide.
func PartFocus(palette Palette, declared *Declarations) PartFocusLook {
	return PartFocusLook{Edge: palette.Rail, Ring: palette.AccSoft, EdgeWidth: palette.BorderWidth, Width: float32(declared.ChromeNumber("set-focus-ring", "px"))}
}

// partFocus gives part the focus of a part in place of the ring of the system: while shown, the edge around its box, whose corners
// have radius, and the ring outside the edge, as the page draws its outline and its shadow.
func (s *Shell) partFocus(part ui.Element, shown bool, radius float32) ui.Element {
	focus := PartFocus(s.palette, s.options.Declared)
	return part.FocusRing(false).DrawOver(func(p *ui.Painter, r ui.Rect) {
		if !shown {
			return
		}
		// Stroke draws a line inside its rectangle, so each line takes the rectangle that its outer edge bounds; a corner of a box that
		// has a radius grows by as much, and a square corner stays square, as the page draws an outline and a shadow.
		around := func(by float32) ui.Rect { return ui.Rect{X: r.X - by, Y: r.Y - by, W: r.W + 2*by, H: r.H + 2*by} }
		corner := func(by float32) float32 {
			if radius == 0 {
				return 0
			}
			return radius + by
		}
		outer := focus.EdgeWidth + focus.Width
		p.Stroke(around(outer), focus.Ring, corner(outer), focus.Width)
		p.Stroke(around(focus.EdgeWidth), focus.Edge, corner(focus.EdgeWidth), focus.EdgeWidth)
	})
}

// selectFocus gives the box of a select the ring of its open list or the focus of a part (F1987-6.27): while open, the ring of color
// width wide outside the box, as the page draws box-shadow:0 0 0 <width> <color> over [aria-expanded="true"]; else, while focused, the
// focus of a part, as partFocus draws it.
func (s *Shell) selectFocus(part ui.Element, open, focused bool, radius float32, color ui.Color, width float32) ui.Element {
	if !open {
		return s.partFocus(part, focused, radius)
	}
	return part.FocusRing(false).DrawOver(func(p *ui.Painter, r ui.Rect) {
		corner := float32(0)
		if radius != 0 {
			corner = radius + width
		}
		p.Stroke(ui.Rect{X: r.X - width, Y: r.Y - width, W: r.W + 2*width, H: r.H + 2*width}, color, corner, width)
	})
}

// edgeFocus gives a field of a border the ring of its focus (F1987-6.38): while shown, the ring of color, as wide as the ring of the focus
// of a part, outside the box, as the page draws box-shadow:0 0 0 <set-focus-ring> <color> at :focus. The line of the focus is the border
// of the field, which the caller colors rail while it is focused.
func (s *Shell) edgeFocus(part ui.Element, shown bool, radius float32, color ui.Color) ui.Element {
	width := PartFocus(s.palette, s.options.Declared).Width
	return part.FocusRing(false).DrawOver(func(p *ui.Painter, r ui.Rect) {
		if !shown {
			return
		}
		corner := float32(0)
		if radius != 0 {
			corner = radius + width
		}
		p.Stroke(ui.Rect{X: r.X - width, Y: r.Y - width, W: r.W + 2*width, H: r.H + 2*width}, color, corner, width)
	})
}
