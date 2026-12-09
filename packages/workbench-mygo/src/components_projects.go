// The project tab components of the mygo workbench (F1290-11): the column of the project tabs beside the work area and the row of the
// project tabs under it. chrome.go composes them, and each draws its object with the builder chain of the function it replaced.
package workbench

import "github.com/egoist/mygo/ui"

// drawProjectColumn draws the column of the project tabs at place left or right of the work area, the component projectColumn, as wide
// as width. A press anywhere in it makes the frame the scope of the text size, so the row around the column observes the input; the row
// stretches the column to the height of the work area.
func (s *Shell) drawProjectColumn(c *ui.Context, width float32, place string) {
	pad := s.frameLength(s.metrics.projectColumnPad)
	ui.Row(c).Shrink(0).FillHeight().AlignItems(ui.Stretch).ObserveInput(s.placeInput(FrameScope())).Children(func() {
		s.projectColumn(c, "core.projects.column", func() {
			for _, project := range s.projects {
				s.drawProjectTab(c, project, true, width-2*pad-s.palette.BorderWidth)
			}
			s.chromeBarAdd(c, "core.project-tab.add", "core.projects.browse", "+", nil, "column")
		}, "프로젝트 탭", place)
	})
}

// drawProjectRow draws the row of the project tabs under the work area, the component projectRow: the tabs in one line, then the add button
// (docs/spec/settings.md#values, projectTabs = bottom). The column around it stretches it across the window.
func (s *Shell) drawProjectRow(c *ui.Context) {
	s.projectRow(c, func() {
		for _, project := range s.projects {
			s.drawProjectTab(c, project, false, 0)
		}
		s.chromeBarAdd(c, "core.project-tab.add", "core.projects.browse", "+", nil, "project")
	}, "프로젝트 탭")
}
