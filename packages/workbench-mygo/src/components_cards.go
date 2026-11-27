// The group card components of the mygo workbench (F1290): the frame, the header and its parts of a group card. A draw function of
// group_cards.go composes them, and each draws its object with the builder chain of the draw function that it replaced.
package workbench

import (
	"github.com/egoist/mygo/ui"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// groupFrame draws the frame of the group card id on its drawn rectangle rect: the border and the radius of a card, drawn over the
// header so the line runs around the whole card and the header keeps its rounded corners (docs/spec/groups.md#drawing).
func (s *Shell) groupFrame(c *ui.Context, id string, rect layout.Rect, inset float32) {
	ui.Box(c).Absolute().Left(float32(rect.X)+inset).Top(float32(rect.Y)+inset).Size(float32(rect.W), float32(rect.H)).
		Border(s.palette.CardBorder(), s.frameColor(id)).Radius(s.palette.CardRadius()).PassThrough()
}

// groupHeadBox draws the clipped box of the header of a group card, whose header rectangle is head, with the rounded top corners of the
// card; children draw the header in it.
func (s *Shell) groupHeadBox(c *ui.Context, head layout.Rect, inset float32, children func()) {
	radius := s.palette.CardRadius()
	ui.Box(c).Absolute().Left(float32(head.X)+inset).Top(float32(head.Y)+inset).Size(float32(head.W), float32(head.H)).Radius(radius, radius, 0, 0).Clip().
		Children(children)
}

// groupSeamFrame draws the line of the group card id at the seam, where the frame has no border of its own: the mark of its focus colors
// that line (docs/spec/groups.md#drawing).
func (s *Shell) groupSeamFrame(c *ui.Context, id string, rect layout.Rect, inset float32) {
	line := s.palette.BorderWidth
	ui.Box(c).Absolute().Left(float32(rect.X)+inset-line).Top(float32(rect.Y)+inset-line).Size(float32(rect.W)+2*line, float32(rect.H)+2*line).
		Border(line, s.frameColor(id)).PassThrough()
}

// groupHeader draws the header row of the group card id, a band of width and height with the look of the group head, and the padding
// pad at its sides; children draw its content.
func (s *Shell) groupHeader(c *ui.Context, id string, width, height, pad float32, children func()) {
	m := s.metrics
	look := s.palette.GroupLook(s.planes.Level(id)+1, s.metrics.groupFillFade)
	ui.Row(s.binder.Name(c, "core.group.header", id)).Size(width, height).PaddingX(pad).AlignItems(ui.Center).Gap(m.cardHeadGap).Clip().
		Role(ui.RoleGroup).Label("core.group.header").BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(look.Line).Background(look.Head).Children(children)
}

// groupNameText draws the name of a group card in its header: one line of the text size size that ends in an ellipsis.
func (s *Shell) groupNameText(c *ui.Context, name string, size float32) {
	m := s.metrics
	ui.Text(c, name).SingleLine().Ellipsis("…").LineHeight(m.lineHeight).FontSize(size).TextColor(s.palette.Fg)
}

// groupActionsRow draws the row of the head tools of a group card that the header shows in place of its folded buttons.
func (s *Shell) groupActionsRow(c *ui.Context, children func()) {
	m := s.metrics
	ui.Row(c).Gap(m.cardActsGap).Padding(m.cardActsPad).Radius(s.radiusSmall()).Border(s.palette.BorderWidth, s.palette.Edge).Shrink(0).
		Children(children)
}
