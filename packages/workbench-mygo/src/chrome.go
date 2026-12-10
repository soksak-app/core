package workbench

import (
	"fmt"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The chrome bar and the tabs of the spaces. The buttons, their order and their commands are those of packages/workbench/index.html
// and projects.js.

// keepControls takes the area of the window buttons that the host answered with windowControls or with the chrome of a
// preparation, and keeps its end x + w as the width that the first row leaves to the buttons, as applyControls of
// packages/workbench/index.html sets --controls-w. An answer without buttons (w 0) sets nothing, so the row keeps the width of
// the last answer with buttons, and 0 before any.
func (s *Shell) keepControls(at layout.Rect) {
	// An answer without buttons states that the window shows none, so the verification has no buttons to measure (check W).
	if at.W <= 0 {
		s.surfaces.controls = nil
		return
	}
	s.surfaces.controls = &at
	s.controlsWidth = float32(at.X + at.W)
}

// settingChange is the parameter of core.settings.change that writes a value of a side switch to its scope
// (docs/spec/settings.md#scope-of-a-control).
type settingChange struct {
	Key   string `json:"key"`
	Value bool   `json:"value"`
	Scope string `json:"scope"`
}

// appliedPatch is the parameter of core.settings.set that writes value of key to the scope that the applied value of key comes
// from (docs/spec/settings.md#scope-of-a-control).
func (s *Shell) appliedPatch(key string, value any) settingsPatchParam {
	return settingsPatchParam{Patch: map[string]any{key: value}, Scope: s.settings.Source(key)}
}

// renameOnDoubleClick begins the rename of a tab when the release of a double click lands on it, as dblclick of a page follows that
// release. The second press stays on the tab until then, and a press that leaves the tab begins nothing.
func (s *Shell) renameOnDoubleClick(name ui.Element, target renameTarget) {
	doubled := name.DoubleClicked()
	if doubled {
		s.doublePressed = target
	}
	clicked := name.Clicked()
	switch {
	case s.doublePressed != target:
	case clicked:
		s.doublePressed = renameTarget{}
		s.binder.run("core.rename.begin", target)
	case !name.Pressed():
		s.doublePressed = renameTarget{}
	}
}

// projectTabDrag is the value that a project tab drags.
type projectTabDrag struct{ id string }

// drawProjectTab draws the tab of project: projectColumnTab of the spec in the column of the project tabs, as wide as width, and
// projectTab in the title bar and in the row under the work area, in front on the color of the project. A press shows the project, a
// double press renames it, a drag moves it onto the place of another project tab, and its close control closes it.
func (s *Shell) drawProjectTab(c *ui.Context, project projectRecord, column bool, width float32) {
	target := renameTarget{"project", project.ID}
	if s.renaming != nil && s.renaming.renameTarget == target {
		if column {
			s.drawRenameField(c, width, s.frameFont(s.textControl()), false)
			return
		}
		s.drawRenameField(c, s.frameLength(s.metrics.barTabRootW), s.frameFont(s.textControl()), false)
		return
	}
	// silent: shownActivities gives the activities of the tabs, the group cards, the projects and the spaces; a project tab reads only those of the projects.
	_, _, activities, _ := s.shownActivities()
	var activity func(icon float32)
	if act := activities[project.ID]; act != "" {
		activity = func(icon float32) { s.drawActivity(c, "core.activity.project", project.ID, act, icon) }
	}
	// default: a project of no color is in front on the rail, which a tint of no color leaves.
	var tint ui.Color
	if project.Color != "" {
		tint = ui.Hex(project.Color)
	}
	pick := func() ui.Element {
		return s.binder.Press(c, "core.project-tab", "core.project.activate", project.ID, idParam{project.ID})
	}
	decorate := func(chip ui.Element) {
		s.renameOnDoubleClick(chip, target)
		chip.Drag(projectTabDrag{project.ID})
		if held, ok := ui.Drop[projectTabDrag](chip); ok {
			s.dropProjectTab(held.id, project.ID)
		}
	}
	closing := func() ui.Element {
		return s.binder.Press(c, "core.project-tab.close", "core.project.close", project.ID, idParam{project.ID})
	}
	key := "project-" + project.ID
	if column {
		s.projectColumnTab(c, key, project.Title, project.ID == s.active, tint, width, pick, decorate, activity, closing)
		return
	}
	s.projectTab(c, key, project.Title, project.ID == s.active, tint, pick, decorate, activity, closing)
}

// dropProjectTab moves the project of a dragged tab to the place of the tab that it was dropped on.
func (s *Shell) dropProjectTab(dragged, onto string) {
	at := func(id string) int {
		return slices.IndexFunc(s.projects, func(project projectRecord) bool { return project.ID == id })
	}
	if from := at(dragged); from >= 0 {
		s.binder.run("core.project.move", map[string]any{"id": dragged, "delta": at(onto) - from})
	}
}

// projectTabsPlace is the setting of the place of the project tabs.
func (s *Shell) projectTabsPlace() string {
	place, ok := s.settings.Value("projectTabs").(string)
	if !ok {
		s.fail(fmt.Errorf("the setting projectTabs has no text"))
	}
	return place
}

// projectColumnWidth is the width of the column of the project tabs at the left of the work area, and 0 while the window has none there.
func (s *Shell) projectColumnWidth() float32 {
	return s.sideColumnWidth("left")
}

// rightColumnWidth is the width of the column of the project tabs at the right of the work area, and 0 while the window has none there.
func (s *Shell) rightColumnWidth() float32 {
	return s.sideColumnWidth("right")
}

// sideColumnWidth is the width of the column of the project tabs at place left or right, and 0 while the window shows another place or
// the project home. It is the width of the component projectColumn, project-column-w at the frame text size.
func (s *Shell) sideColumnWidth(place string) float32 {
	if s.inHome() || s.projectTabsPlace() != place {
		return 0
	}
	return s.frameLength(s.metrics.projectColumnW)
}

// bottomRowHeight is the height of the row of the project tabs under the work area, and 0 while the window has none there: a project tab
// of the chip height, the padding above and below it, and the border of the top edge, the height of the component projectRow (docs/spec/settings.md#values, projectTabs = bottom).
func (s *Shell) bottomRowHeight() float32 {
	if s.inHome() || s.projectTabsPlace() != "bottom" {
		return 0
	}
	return s.frameLength(s.metrics.projectChipH) + 2*s.frameLength(s.metrics.projectColumnPad) + s.palette.BorderWidth
}

// BalanceIcon is the icon of the card auto-arrange button for the arrangement that its command runs: layout-grid for even, and
// columns-3 for resize (docs/spec/settings.md#controls).
func BalanceIcon(arrange string) string {
	if arrange == "even" {
		return "layout-grid"
	}
	return "columns-3"
}
