package workbench_test

import "github.com/egoist/mygo/ui"

// frameSidebar draws children in a box of width and height, as the frame of a window sidebar holds its body: shown is the pointer over
// the box or the focus in it, which shows the × of the head (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func frameSidebar(c *ui.Context, width, height float32, children func(c *ui.Context, shown bool)) {
	box := ui.Column(c).Size(width, height)
	box.Children(func() { children(c, box.Hovered() || box.FocusWithin()) })
}
