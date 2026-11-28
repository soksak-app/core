package workbench

import (
	"github.com/egoist/mygo/ui"
)

// The components of the plain controls of the mygo workbench (F1290-12). Each component draws one visible object of a page with the
// builder chain, and a page calls it instead of setting the look itself.

// field gives a text field the look of an input: it starts as wide as twenty figures, the size that an input takes by default,
// and the browser rings it while it has the focus.
func (p PlainControls) field(c *ui.Context, field ui.Element) ui.Element {
	focused, ring := field.Focused(), p.ringColor(c)
	return field.Basis(p.Figures*p.textWidth(c, "0")+2*(p.PadX+p.EdgeW)).Height(p.Height).Padding(p.PadY, p.PadX, p.PadY, p.PadX).
		Border(p.EdgeW, p.Edge).Radius(p.Radius).Background(p.Background).TextColor(p.Fg).PlaceholderColor(p.Placeholder).FontSize(p.Size).
		DrawOver(func(painter *ui.Painter, box ui.Rect) {
			if focused {
				p.ring(painter, box, p.Radius, ring)
			}
		})
}
