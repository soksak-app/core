// The component set of the mygo workbench (F1290). Each visible object of a screen is drawn by a component of this file or of
// components_cards.go, and a draw function composes these components instead of calling the ui primitives itself. A component draws
// its object with the builder chain and the values of the draw function that it replaced, so the look does not change.
package workbench

import (
	"fmt"
	"slices"
	"strings"
	"sync"

	"github.com/egoist/mygo/ui"
	"github.com/go-text/typesetting/segmenter"
)

// refusedChoices holds the refusals of choiceOr already recorded, so a wrong value that every frame repeats is recorded once.
var refusedChoices sync.Map

// choiceOr is value when it is one of values, the values of the choice param of the component component; any other value records the
// error once and is fallback, the default of the choice, so a wrong value of a plugin tree costs no frame (F1987-38.45).
func (s *Shell) choiceOr(component, param, value, fallback string, values ...string) string {
	if slices.Contains(values, value) {
		return value
	}
	line := fmt.Sprintf("%s: %s %s is not one of %s", component, param, value, strings.Join(values, ", "))
	if _, recorded := refusedChoices.LoadOrStore(line, true); !recorded && s.events != nil {
		s.events.Error(line)
	}
	return fallback
}

// surfaceStateText draws the state of a native surface that shows no view, in the body text size and the muted color.
func (s *Shell) surfaceStateText(c *ui.Context, text string) {
	s.genericText(c, "", text, false, false, "default", "muted", "default")
}

// surfaceSlot draws the slot of the native surface id, which fills the space of its card or section.
func surfaceSlot(c *ui.Context, id string, children func()) {
	ui.Box(c.Key(SurfaceSlot{ID: id})).FillWidth().FillHeight().Role(ui.RoleGroup).Children(children)
}

// placedSlot holds the surface id absolutely at x and y, in w by h, as surfaceSlot holds it in a card: a layer seats a spec surface in it.
func placedSlot(c *ui.Context, id string, x, y, w, h float32, children func()) {
	ui.Box(c.Key(SurfaceSlot{ID: id})).Absolute().Left(x).Top(y).Size(w, h).Role(ui.RoleGroup).Children(children)
}

// placedView draws a native view absolutely at x and y, in w by h: the dialog surface and the views behind a dialog use it.
func placedView(c *ui.Context, view, key uintptr, x, y, w, h float32) {
	ui.NativeView(c, view, key).Absolute().Left(x).Top(y).Size(w, h)
}

// surfaceView draws the native view of a surface in its size, and passes the input of the view to onInput.
func surfaceView(c *ui.Context, view, key uintptr, width, height float32, onInput func(ui.InputEvent), afterLayout ...func(ui.Rect)) {
	native := ui.NativeView(c, view, key).Size(width, height)
	if len(afterLayout) > 0 && afterLayout[0] != nil {
		native.AfterLayout(afterLayout[0])
	}
	native.ObserveInput(onInput)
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
				ui.Text(c, text).NoWrap().Font(family).LineHeight(lineHeight).FontSize(size).TextColor(color)
			})
			return
		}
	}
	// The text is drawn in the family that it is measured in, so the cut and the drawn line agree (#F2181).
	ui.Text(c, text).SingleLine().Ellipsis(tabEllipsis).Font(family).LineHeight(lineHeight).FontSize(size).MaxWidth(width).TextColor(color)
}

// drawDividers draws the grab area of each boundary over the cards and returns the grips to paint over the rail: each stretch of a
// divider draws its grip at its center while it holds the grip, so no grip reaches into a header (docs/spec/groups.md#drawing). inset is
// the origin of the plane in its parent. The grab area takes the pointer over its whole area, also over the edges of the native views of the
// cards beside it, which it covers, as the window overlays give that area to the page of the Wails and Tauri hosts
// (docs/spec/native-surfaces.md#surface-host-container). Each grab area is planeDivider of the spec, whose gestures dividerInput takes: a
// double press centers the boundary and a drag moves it.
func (s *Shell) drawDividers(c *ui.Context, inset float32) []dividerGrip {
	dividers := s.planeDividers()
	items := s.items(dividers)
	grips := make([]dividerGrip, 0, len(dividers))
	for i, divider := range dividers {
		held := s.held != nil && s.held.item == items[i]
		grip, color, shown := s.planeDivider(c, ui.Rect{X: float32(divider.X) + inset, Y: float32(divider.Y) + inset, W: float32(divider.W), H: float32(divider.H)},
			"core.divider", "core.boundary.move", items[i], divider.Axis, divider.Grip, held, s.dividerInput(divider.Divider, items[i]))
		if shown {
			grips = append(grips, dividerGrip{rect: grip, color: color})
		}
	}
	return grips
}

// overlayLayer draws children in a layer over the window, above the workbench and its native views.
func overlayLayer(c *ui.Context, children func()) {
	ui.Overlay(c, children)
}

// surfaceRoom keeps the room of a native view that stands behind a dialog, width by height, and draws nothing in it.
func surfaceRoom(c *ui.Context, width, height float32) {
	ui.Spacer(c).Size(width, height)
}
