// The component set of the mygo workbench (F1290). Each visible object of a screen is drawn by a component of this file or of
// components_cards.go, and a draw function composes these components instead of calling the ui primitives itself. A component draws
// its object with the builder chain and the values of the draw function that it replaced, so the look does not change.
package workbench

import (
	"github.com/egoist/mygo/ui"
	"github.com/go-text/typesetting/segmenter"
)

// surfaceStateText draws the state of a native surface that shows no view, in the body text size and the muted color.
func (s *Shell) surfaceStateText(c *ui.Context, text string) {
	ui.Text(c, text).FontSize(s.textBody()).TextColor(s.palette.Muted)
}

// surfaceSlot draws the slot of the native surface id, which fills the space of its card or section.
func surfaceSlot(c *ui.Context, id string, children func()) {
	ui.Box(c.Key(SurfaceSlot{ID: id})).FillWidth().FillHeight().Role(ui.RoleGroup).Children(children)
}

// absentSlots draws the elements that stand out of the flow of their parent at no size, so they keep their place in the tree.
func absentSlots(c *ui.Context, children func()) {
	ui.Box(c).Absolute().Size(0, 0).Children(children)
}

// drawCutText draws text on one line cut to width as CSS text-overflow: ellipsis cuts it: as many leading graphemes as fit beside
// the ellipsis, which ends them. The first grapheme of a line is cut at the end of the room rather than replaced by the ellipsis, so
// a room narrower than that grapheme and the ellipsis shows the grapheme clipped without the ellipsis
// (docs/spec/example-model.md#card-tabs); the ellipsis of the mygo library would draw the ellipsis alone there. A text element does
// not clip its own glyphs, so a box of the width of the room clips the line.
func drawCutText(c *ui.Context, text string, size, lineHeight float32, family string, color ui.Color, width float32) {
	if spanWidth(c, ui.Span{Text: text, Size: size, Font: family}) > width {
		var graphemes segmenter.Segmenter
		graphemes.Init([]rune(text))
		first := graphemes.GraphemeIterator()
		first.Next()
		if spanWidth(c, ui.Span{Text: string(first.Grapheme().Text) + tabEllipsis, Size: size, Font: family}) > width {
			ui.Box(c).Width(max(width, 0)).Clip().Children(func() {
				ui.Text(c, text).NoWrap().LineHeight(lineHeight).FontSize(size).TextColor(color)
			})
			return
		}
	}
	ui.Text(c, text).SingleLine().Ellipsis(tabEllipsis).LineHeight(lineHeight).FontSize(size).MaxWidth(width).TextColor(color)
}
