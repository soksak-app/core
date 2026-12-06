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

// placedView draws a native view absolutely at x and y, in w by h: the dialog surface and the views behind a dialog use it.
func placedView(c *ui.Context, view, key uintptr, x, y, w, h float32) {
	ui.NativeView(c, view, key).Absolute().Left(x).Top(y).Size(w, h)
}

// surfaceView draws the native view of a surface in its size, and passes the input of the view to onInput.
func surfaceView(c *ui.Context, view, key uintptr, width, height float32, onInput func(ui.InputEvent)) {
	ui.NativeView(c, view, key).Size(width, height).ObserveInput(onInput)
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

// drawDividers draws the grab area of each boundary over the cards and returns the grips to paint over the rail: each stretch of a
// divider draws its grip at its center while it holds the grip, so no grip reaches into a header (docs/spec/groups.md#drawing). inset is
// the origin of the plane in its parent. The grab area takes the pointer over its whole area, also over the edges of the native views of the
// cards beside it, which it covers, as the window overlays give that area to the page of the Wails and Tauri hosts
// (docs/spec/native-surfaces.md#surface-host-container).
func (s *Shell) drawDividers(c *ui.Context, inset float32) []dividerGrip {
	dividers := s.planeDividers()
	items := s.items(dividers)
	grips := make([]dividerGrip, 0, len(dividers))
	m := s.metrics
	for i, divider := range dividers {
		s.binder.Control(c, "core.divider", "core.boundary.move", items[i])
		cursor, across, along := ui.CursorResizeEW, m.gripThickness, m.gripLength
		if divider.Axis == "y" {
			cursor, across, along = ui.CursorResizeNS, m.gripLength, m.gripThickness
		}
		// The focus stays where it is under a press, as a press on the element of a boundary is a drag and not a move of the keys.
		box := ui.Box(c).Role(ui.RoleSplitter).Absolute().Left(float32(divider.X)+inset).Top(float32(divider.Y)+inset).
			Size(float32(divider.W), float32(divider.H)).Cursor(cursor).Focusable().KeepFocus().FocusRing(false).
			HandleInput(s.dividerInput(divider.Divider, items[i]))
		color := faded(s.palette.Muted, m.gripMix)
		if box.Hovered() || box.FocusVisible() || (s.held != nil && s.held.item == items[i]) {
			color = s.palette.Focus
		}
		if !divider.Grip {
			continue
		}
		grips = append(grips, dividerGrip{
			rect:  ui.Rect{X: float32(divider.X) + (float32(divider.W)-across)/2, Y: float32(divider.Y) + (float32(divider.H)-along)/2, W: across, H: along},
			color: box.AnimateColor("grip", color, ui.Animation{Duration: m.gripTransition}),
		})
	}
	return grips
}

// drawStageEdge draws the line around the stage of width by height at x, y of the box it is drawn in, under the cards. Its corners are
// those of the rail, and a stage without a padding has square corners.
func (s *Shell) drawStageEdge(c *ui.Context, x, y, width, height float32) {
	border, radius := s.palette.BorderWidth, s.palette.Radius+s.palette.StagePad()
	if s.palette.Seam() {
		radius = 0
	}
	ui.Box(c).Absolute().Left(x).Top(y).Size(width, height).BorderWidth(border, border, border, border).BorderColor(s.palette.Rule).Radius(radius).PassThrough()
}

// overlayLayer draws children in a layer over the window, above the workbench and its native views.
func overlayLayer(c *ui.Context, children func()) {
	ui.Overlay(c, children)
}

// surfaceRoom keeps the room of a native view that stands behind a dialog, width by height, and draws nothing in it.
func surfaceRoom(c *ui.Context, width, height float32) {
	ui.Spacer(c).Size(width, height)
}
