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
			ui.Text(c, "+").SingleLine().FontSize(s.frameFont(s.step("size-title"))).TextColor(s.palette.Muted)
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
		s.drawBarAdd(c, s.binder.Press(c, "core.project-tab.add", "core.projects.browse", "", nil), true)
	})
}

// drawColumnTab draws a tab of the column. The column is wide enough only for the name, so the close button stands over the name until
// the pointer or the focus is on the tab.
func (s *Shell) drawColumnTab(c *ui.Context, tab barTab, width float32) {
	if s.renaming != nil && s.renaming.renameTarget == tab.rename {
		s.drawRenameField(c, width, s.frameFont(s.textControl()))
		return
	}
	m := s.metrics
	chip := ui.Box(c.Key(tab.key)).FillWidth().Height(s.frameLength(m.projectTabH)).Shrink(0).Radius(s.radiusSmall())
	color, fill := s.barTabColors(tab, chip.Hovered())
	size := s.frameFont(s.textControl())
	inset := s.frameLength(m.projectTabXInset)
	tab.drop(chip)
	chip.Background(fill).Children(func() {
		name := tab.pick()
		s.renameOnDoubleClick(name, tab.rename)
		// The icon of the activity and the name stand centred together: the name is centred in the room after the icon and its gap, and
		// the icon stands before the name over that room (docs/spec/activity.md#drawing).
		pad := s.frameLength(m.projectTabPad)
		icon, gap := s.activityMark(size)
		lead := float32(0)
		if tab.activity != "" {
			lead = icon + gap
		}
		name.Drag(tab.drag).Fill().Padding(0, pad, 0, pad+lead).Center().Label(tab.title).Tooltip(tab.title).Children(func() {
			ui.Text(c, tab.title).SingleLine().Ellipsis("…").FontSize(size).TextColor(color)
		})
		if tab.activity != "" {
			text := min(spanWidth(c, ui.Span{Text: tab.title, Size: size, Font: s.fontFamily()}), width-2*pad-lead)
			ui.Box(c).Absolute().Left((width - lead - text) / 2).Top((s.frameLength(m.projectTabH) - icon) / 2).Children(func() {
				s.drawActivity(c, tab.activityName, tab.id, tab.activity, icon)
			})
		}
		closing := tab.close()
		closing.Absolute().Top(inset).Right(inset).PaddingX(s.frameLength(m.barXPad)).Label("닫기").Tooltip("닫기")
		if !chip.Hovered() && !closing.FocusVisible() {
			closing.Opacity(0)
		}
		closing.Children(func() {
			ui.Text(c, tabCloseMark).SingleLine().FontSize(size).TextColor(color)
		})
	})
}
