package workbench

import "github.com/egoist/mygo/ui"

// drawAbsent creates the element of Absent: it has no size and draws nothing, and takes the press of its command as a button.
func (b *Binder) drawAbsent(c *ui.Context, name, command, item string, params any) ui.Element {
	return ui.Box(b.next(c, name, command, item, params)).Size(0, 0).Role(ui.RoleButton).OnClick(func() { b.run(command, params) })
}
