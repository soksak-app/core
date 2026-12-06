// The components of the plane of the mygo workbench that paint on the canvas of the plane: the rail with the focus mark, the boundary
// lines and the grips of the dividers. Each component paints one visible object, and the plane composes them under and over its cards.

package workbench

import (
	"github.com/egoist/mygo/ui"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// planeUnder paints what lies under the cards of the plane: the solid stretches of the boundary lines.
func (s *Shell) planeUnder(inset float32, rules []planeRule) func(*ui.Painter, ui.Rect) {
	return func(p *ui.Painter, r ui.Rect) { s.drawRules(p, r, inset, rules, false) }
}

// planeOver paints what lies over the cards of the plane: the rail with the focus mark, the grips of the dividers and the stretches of the
// boundary lines that the fullRule setting places over the cards. The dividers return their grips while the cards are drawn, after this
// painter is made, so it reads them through grips when it paints.
func (s *Shell) planeOver(inset float32, rules []planeRule, grips *[]dividerGrip) func(*ui.Painter, ui.Rect) {
	return func(p *ui.Painter, r ui.Rect) {
		s.drawRail(p, r, inset)
		paintGrips(p, r, inset, *grips)
		s.drawRules(p, r, inset, rules, true)
	}
}

// drawRail draws the rail outline and the focus corners over the cards of the stage. inset is the origin of the plane in the stage.
func (s *Shell) drawRail(p *ui.Painter, stage ui.Rect, inset float32) {
	at := func(x, y float64) (float32, float32) {
		return stage.X + inset + float32(x), stage.Y + inset + float32(y)
	}
	for _, group := range s.railGroups() {
		path := outlinePath(group.Outline, at)
		p.StrokePath(&path, s.palette.BorderWidth, s.palette.Rail)
	}
	mark := s.focusMark()
	if mark == nil {
		return
	}
	const length, thick = 14, 1 // The chrome metrics focus-mark-len and focus-mark-t.
	left, top := at(mark.X, mark.Y)
	right, bottom := left+float32(mark.W), top+float32(mark.H)
	for _, corner := range []ui.Rect{{X: left, Y: top, W: length, H: thick}, {X: left, Y: top, W: thick, H: length},
		{X: right - length, Y: top, W: length, H: thick}, {X: right - thick, Y: top, W: thick, H: length},
		{X: left, Y: bottom - thick, W: length, H: thick}, {X: left, Y: bottom - length, W: thick, H: length},
		{X: right - length, Y: bottom - thick, W: length, H: thick}, {X: right - thick, Y: bottom - length, W: thick, H: length}} {
		p.Fill(corner, s.palette.Focus, 0)
	}
}

// paintGrips paints the grips of the dividers. The grips lie over the rail, whose outline runs along the boundaries.
func paintGrips(p *ui.Painter, stage ui.Rect, inset float32, grips []dividerGrip) {
	for _, grip := range grips {
		rect := grip.rect
		rect.X += stage.X + inset
		rect.Y += stage.Y + inset
		p.Fill(rect, grip.color, min(rect.W, rect.H)/2)
	}
}

// drawRules paints the boundary lines. The solid stretches lie under the cards. The rest of a line, where a card crosses it, follows the
// fullRule setting: it lies under the cards, over them and their surfaces, or is not drawn. over tells which of the two layers this is.
func (s *Shell) drawRules(p *ui.Painter, stage ui.Rect, inset float32, rules []planeRule, over bool) {
	place, _ := s.settings.Value("fullRule").(string) // silent: the settings store checks the type of the value.
	for _, rule := range rules {
		color := s.palette.Rule
		if rule.Virtual {
			if place == "none" || (place == "over") != over {
				continue
			}
			color = faded(color, s.metrics.lineCrossingMix)
		} else if over {
			continue
		}
		p.Fill(ruleRect(rule, s.plane.Width(), s.plane.Height(), stage, inset, s.palette.StagePad()), color, 0)
	}
}

// dividerGrip is the bar that a divider shows at its center, in the coordinates of the plane.
type dividerGrip struct {
	rect  ui.Rect
	color ui.Color
}

// outlinePath returns the path of an outline, with each point of the plane placed in the stage by at.
func outlinePath(outline layout.Outline, at func(x, y float64) (float32, float32)) ui.Path {
	var path ui.Path
	for _, step := range OutlineDrawSteps(outline) {
		x, y := at(step.X, step.Y)
		switch step.Op {
		case DrawMove:
			path.MoveTo(x, y)
		case DrawLine:
			path.LineTo(x, y)
		case DrawCube:
			c1x, c1y := at(step.C1X, step.C1Y)
			c2x, c2y := at(step.C2X, step.C2Y)
			path.CubeTo(c1x, c1y, c2x, c2y, x, y)
		case DrawClose:
			path.Close()
		}
	}
	return path
}
