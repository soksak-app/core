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
