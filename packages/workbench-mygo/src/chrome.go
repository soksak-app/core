package workbench

import (
	"fmt"
	"math"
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
	s.surfaces.controls = &at
	if at.W > 0 {
		s.controlsWidth = float32(at.X + at.W)
	}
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

// barTab is a tab of a bar, the .bar-tab of packages/workbench/app.css: a chip that holds its name and its close button. The chip of the selected tab
// takes the rail color, or tint when the tab has a color of its own.
type barTab struct {
	key, title string
	on         bool
	tint       string
	rename     renameTarget
	radius     [4]float32
	pick       func() ui.Element
	close      func() ui.Element
	// drag is the value that the tab drags, and drop takes a value dropped on it, for a tab that can change places.
	drag any
	drop func(chip ui.Element)
	// activity is the activity of the project or the space id of the tab, "" for none, and activityName the element name of its icon.
	id, activity, activityName string
	// project marks the tab of a project, which is the project chip of the top bar: its height and padding are the declared project chip values.
	project bool
}

// barTabColors returns the text color and the fill of a tab.
func (s *Shell) barTabColors(tab barTab, hovered bool) (ui.Color, ui.Color) {
	m := s.metrics
	if tab.on {
		if tab.tint != "" {
			return s.palette.Fg, faded(ui.Hex(tab.tint), m.projectTabMix)
		}
		if !tab.project {
			return s.palette.Fg, s.palette.AccSoft
		}
		return s.palette.Fg, faded(s.palette.Rail, m.chipOnMix)
	}
	if hovered {
		return s.palette.Fg3, faded(s.palette.Fg, m.chipHoverMix)
	}
	return s.palette.Fg3, ui.Transparent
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

// projectTab describes the tab of a project. The tab of the shown project has the color of the project.
func (s *Shell) projectTab(c *ui.Context, project projectRecord) barTab {
	radius := s.metrics.barTabRadius
	// silent: shownActivities gives the activities of the tabs, the group cards, the projects and the spaces; a project tab reads only those of the projects.
	_, _, activities, _ := s.shownActivities()
	return barTab{key: "project-" + project.ID, title: project.Title, on: project.ID == s.active, tint: project.Color, rename: renameTarget{"project", project.ID}, project: true,
		id: project.ID, activity: activities[project.ID], activityName: "core.activity.project",
		radius: [4]float32{radius, radius, radius, radius}, drag: projectTabDrag{project.ID},
		drop: func(chip ui.Element) {
			if held, ok := ui.Drop[projectTabDrag](chip); ok {
				s.dropProjectTab(held.id, project.ID)
			}
		},
		pick: func() ui.Element {
			return s.binder.Press(c, "core.project-tab", "core.project.activate", project.ID, idParam{project.ID})
		},
		close: func() ui.Element {
			return s.binder.Press(c, "core.project-tab.close", "core.project.close", project.ID, idParam{project.ID})
		}}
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
// the project home.
func (s *Shell) sideColumnWidth(place string) float32 {
	if s.inHome() || s.projectTabsPlace() != place {
		return 0
	}
	return float32(math.Round(float64(s.frameLength(s.metrics.projectColumnW))))
}

// bottomRowHeight is the height of the row of the project tabs under the work area, and 0 while the window has none there: a project tab,
// the padding above and below it, and the border of the top edge (docs/spec/settings.md#values, projectTabs = bottom).
func (s *Shell) bottomRowHeight() float32 {
	if s.inHome() || s.projectTabsPlace() != "bottom" {
		return 0
	}
	return s.frameLength(s.metrics.projectTabH) + 2*s.frameLength(s.metrics.projectColumnPad) + s.palette.BorderWidth
}

// drawSidebarEdges draws the button of each hidden side that has a choice at the edge of that side, while the pointer is in the content
// area of the stage (docs/spec/external-sidebars.md#sidebar-head-and-edge). The edges stand over the stage rectangle stage, in window
// coordinates.
func (s *Shell) drawSidebarEdges(c *ui.Context, stage layout.Rect) {
	// The edge is a strip of sidebarEdgeW, sidebarEdgeInset from its side and sidebarEdgeOffset of the stage length short at each end.
	thick := float64(s.frameLength(s.metrics.sidebarEdgeW))
	inset := float64(s.frameLength(s.metrics.sidebarEdgeInset))
	offset := float64(s.metrics.sidebarEdgeOffset)
	alongW, alongH := stage.W*(1-2*offset), stage.H*(1-2*offset)
	choices := s.sidebars.Sides()
	// The edge buttons show while the pointer is in the content area of the stage (design: .area:hover .edge). The area is measured
	// with PassThrough, so it takes no press from the content under it.
	area := ui.Column(c).Absolute().Left(float32(stage.X)).Top(float32(stage.Y)).Size(float32(stage.W), float32(stage.H)).PassThrough()
	_, _, inArea := area.PointerPosition()
	for _, side := range layout.WindowSides {
		// silent: the settings store checks the type of the value of a side.
		if on, _ := s.settings.Value(side).(bool); on || !slices.Contains(choices, side) {
			continue
		}
		var edge layout.Rect
		switch side {
		case "left":
			edge = layout.Rect{X: stage.X + inset, Y: stage.Y + offset*stage.H, W: thick, H: alongH}
		case "right":
			edge = layout.Rect{X: stage.X + stage.W - inset - thick, Y: stage.Y + offset*stage.H, W: thick, H: alongH}
		case "top":
			edge = layout.Rect{X: stage.X + offset*stage.W, Y: stage.Y + inset, W: alongW, H: thick}
		default:
			edge = layout.Rect{X: stage.X + offset*stage.W, Y: stage.Y + stage.H - inset - thick, W: alongW, H: thick}
		}
		if !inArea {
			s.binder.Absent(c, "core.sidebar.edge", "core.settings.change", side, settingChange{Key: side, Value: true, Scope: s.settings.Source(side)})
			continue
		}
		button := s.binder.Press(c, "core.sidebar.edge", "core.settings.change", side, settingChange{Key: side, Value: true, Scope: s.settings.Source(side)})
		button = button.Absolute().Left(float32(edge.X)).Top(float32(edge.Y)).Size(float32(edge.W), float32(edge.H))
		s.styleSidebarEdgeButton(button)
		button.Children(func() {
			s.sidebarEdgeButton(c, button, sideNames[side], side == "left" || side == "right")
		})
	}
}

// BalanceIcon is the icon of the card auto-arrange button for the arrangement that its command runs: layout-grid for even, and
// columns-3 for resize (docs/spec/settings.md#controls).
func BalanceIcon(arrange string) string {
	if arrange == "even" {
		return "layout-grid"
	}
	return "columns-3"
}
