// The project tab components of the mygo workbench (F1290-11): the column of the project tabs beside the work area and the row of the
// project tabs under it. chrome.go composes them, and each draws its object with the builder chain of the function it replaced.
package workbench

import "github.com/egoist/mygo/ui"

func (s *Shell) drawProjectColumn(c *ui.Context, width, height float32, place string) {
	m := s.metrics
	pad := s.frameLength(m.projectColumnPad)
	// The border stands on the inner edge of the column: the right edge of the left column and the left edge of the right column.
	inner, outer := s.palette.BorderWidth, float32(0)
	if place == "right" {
		inner, outer = 0, s.palette.BorderWidth
	}
	ui.Column(s.binder.Name(c, "core.projects.column", "")).Role(ui.RoleGroup).Label("프로젝트 탭").Size(width, height).Shrink(0).Clip().Padding(pad).Gap(s.frameLength(m.projectColumnGap)).
		Background(s.palette.Card).BorderWidth(0, inner, 0, outer).BorderColor(s.palette.Edge).ObserveInput(s.placeInput(FrameScope())).Children(func() {
		for _, project := range s.projects {
			s.drawColumnTab(c, s.projectTab(c, project), width-2*pad-s.palette.BorderWidth)
		}
		add := s.binder.Press(c, "core.project-tab.add", "core.projects.browse", "", nil)
		add.FillWidth().Height(s.frameLength(m.projectTabAddH)).Radius(s.radiusSmall()).Center().Label("+").Children(func() {
			ui.Text(c, "+").SingleLine().FontSize(s.frameFont(m.barAddText)).TextColor(s.palette.Muted)
		})
		if add.Hovered() {
			add.Background(faded(s.palette.Fg, m.chipHoverMix))
		}
	})
}

// drawProjectRow draws the row of the project tabs under the work area: the tabs in one line, then the add button, with the border of its top
// edge (docs/spec/settings.md#values, projectTabs = bottom).
func (s *Shell) drawProjectRow(c *ui.Context, width, height float32) {
	pad := s.frameLength(s.metrics.projectColumnPad)
	ui.Row(c).Size(width, height).Padding(pad).Gap(s.frameLength(s.metrics.tabsGap)).AlignItems(ui.Center).Clip().Background(s.palette.Card).
		BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Edge).Role(ui.RoleGroup).Label("프로젝트 탭").Children(func() {
		for _, project := range s.projects {
			s.drawBarTab(c, s.projectTab(c, project))
		}
		s.drawBarAdd(c, s.binder.Press(c, "core.project-tab.add", "core.projects.browse", "", nil))
	})
}
