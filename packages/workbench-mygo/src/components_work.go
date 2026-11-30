// The work area component of the mygo workbench (F1290-11): the plane of the shown project beside the column of the project tabs,
// and above the row of the project tabs. chrome.go calls it, and it draws its object with the builder chain of the function it replaced.
package workbench

import (
	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// drawWorkArea draws the spaces and the plane of the shown project beside the column of the project tabs at the left or the right, and above
// the row of the project tabs at the bottom. The column runs from under the first row to the status bar; the row runs across the window.
func (s *Shell) drawWorkArea(c *ui.Context, width, height float32) {
	left, right, bottom := s.projectColumnWidth(), s.rightColumnWidth(), s.bottomRowHeight()
	workHeight := height - bottom
	if left == 0 && right == 0 && bottom == 0 {
		s.drawWork(c, width, height)
	} else {
		ui.Column(c).Size(width, height).Children(func() {
			ui.Row(c).Size(width, workHeight).Children(func() {
				if left > 0 {
					s.drawProjectColumn(c, left, workHeight, "left")
				}
				ui.Column(c).Size(width-left-right, workHeight).Children(func() { s.drawWork(c, width-left-right, workHeight) })
				if right > 0 {
					s.drawProjectColumn(c, right, workHeight, "right")
				}
			})
			if bottom > 0 {
				s.drawProjectRow(c, width, bottom)
			}
		})
	}
	// The stage stands below the title bar and the space row, beside the project column. Its edges are drawn over it.
	stageTop := s.chromeHeight() + s.spaceRowHeight()
	s.drawSidebarEdges(c, layout.Rect{X: float64(left), Y: float64(stageTop), W: float64(width - left - right), H: float64(workHeight - s.spaceRowHeight())})
}

// drawSettingsTabPlace takes the content rectangle while the settings tab is in front, which draws over it, so the status bar keeps its
// place at the bottom edge (docs/spec/external-sidebars.md#status-bar).
func (s *Shell) drawSettingsTabPlace(c *ui.Context, width, height float32) {
	ui.Box(c).Size(width, height)
}

// drawPlaceholder draws the placeholder of a tab whose plugin is not loaded: the line of its reason, and under it the action button
// when there is one (button is nil without an action).
func (s *Shell) drawPlaceholder(c *ui.Context, line string, gap float32, button func()) {
	ui.Column(c).Fill().Gap(gap + s.textBody()).Center().Children(func() {
		ui.Text(c, line).LineHeight(s.metrics.lineHeight).FontSize(s.textBody()).TextColor(s.palette.Muted)
		if button != nil {
			button()
		}
	})
}
