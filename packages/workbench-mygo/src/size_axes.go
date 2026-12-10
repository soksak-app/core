package workbench

import "github.com/egoist/mygo/ui"

// sizeFill is the size of an axis that takes the room that its holder leaves, the fill of a size parameter of the spec
// (docs/spec/host-parity.md#components-from-one-spec). A size of 0 is the content of the axis, which the layout gives.
const sizeFill float32 = -1

// sizeAxes sizes the element e on each axis: a px size is the fixed size of the axis, sizeFill grows the axis into the room of its holder
// from no least size (flex 1 1 0 with a zero minimum, as the page writes it), and 0 leaves the axis to the content.
func sizeAxes(e ui.Element, w, h float32) ui.Element {
	switch w {
	case 0:
	case sizeFill:
		e = e.Grow(1).Basis(0).MinWidth(0)
	default:
		e = e.Width(w)
	}
	switch h {
	case 0:
	case sizeFill:
		e = e.Grow(1).Basis(0).MinHeight(0)
	default:
		e = e.Height(h)
	}
	return e
}
