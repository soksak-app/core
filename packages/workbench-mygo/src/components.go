// The component set of the mygo workbench (F1290). Each visible object of a screen is drawn by a component of this file or of
// components_cards.go, and a draw function composes these components instead of calling the ui primitives itself. A component draws
// its object with the builder chain and the values of the draw function that it replaced, so the look does not change.
package workbench

import "github.com/egoist/mygo/ui"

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
