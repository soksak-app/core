// The space row components of the mygo workbench (F1290-11): the row of the spaces of the project and the tab of one space. chrome.go
// composes them, and each draws its object with the builder chain of the function it replaced.
package workbench

import (
	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// drawSpaces draws the row of the spaces of the project, a band of the card color with its edge under it.
func (s *Shell) drawSpaces(c *ui.Context, project *projectRecord, width float32) {
	// The column stretches the row to the width of the work area and gives its input the scope of the frame.
	ui.Column(c).Width(width).AlignItems(ui.Stretch).ObserveInput(s.placeInput(FrameScope())).Children(func() {
		s.spaceRow(c, func() {
			for _, space := range project.Spaces {
				s.drawSpaceTab(c, project, space)
			}
			s.chromeBarAdd(c, "core.space-tab.add", "core.space.add", "+", nil, "space")
		})
	})
}

func (s *Shell) drawSpaceTab(c *ui.Context, project *projectRecord, space layout.Space) {
	target := renameTarget{"space", space.ID}
	if s.renaming != nil && s.renaming.renameTarget == target {
		s.drawRenameField(c, s.frameLength(s.metrics.barTabRootW), s.frameFont(s.textControl()), false)
		return
	}
	_, _, _, activities := s.shownActivities()
	var activity func(icon float32)
	if act := activities[space.ID]; act != "" {
		activity = func(icon float32) { s.drawActivity(c, "core.activity.space", space.ID, act, icon) }
	}
	var closing func() ui.Element
	if len(project.Spaces) > 1 {
		closing = func() ui.Element {
			return s.binder.Press(c, "core.space-tab.close", "core.space.close", space.ID, idParam{space.ID})
		}
	}
	// The tab is spaceTab of the spec, and its close control spaceTabClose.
	s.spaceTab(c, "space-"+space.ID, space.Title, space.ID == project.ActiveSpaceID,
		func() ui.Element {
			return s.binder.Press(c, "core.space-tab", "core.space.activate", space.ID, idParam{space.ID})
		},
		func(chip ui.Element) { s.renameOnDoubleClick(chip, target) }, activity, closing)
}
