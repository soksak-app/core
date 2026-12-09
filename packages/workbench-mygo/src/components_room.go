// The room components of the mygo workbench (F1987-6.82): the parts of the room of the clubhouse plugin, which is a bundled plugin, so the
// workbench draws them from code that scripts/generate-components.mjs writes from docs/spec/components/room.json, as the page does.
package workbench

import "github.com/egoist/mygo/ui"

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomStateDot draws the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its
// session is open, none without an open session, in the tone of state, and returns it.
func (s *Shell) roomStateDot(c *ui.Context, state string) ui.Element {
	fill, ring := s.palette.Edge, ui.Transparent
	switch state {
	case "work":
		fill, ring = s.palette.Rail, ui.Transparent
	case "wait":
		fill, ring = s.palette.Warn, ui.Transparent
	case "idle":
		fill, ring = s.palette.Edge, ui.Transparent
	case "none":
		fill, ring = ui.Transparent, s.palette.Muted
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter/2).Shrink(0).Background(fill).Border(s.palette.BorderWidth, ring)
}

// generated:end roomStateDot
