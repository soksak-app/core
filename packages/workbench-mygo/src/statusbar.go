package workbench

import (
	"fmt"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// statusBarHeight is the height of the status bar of the main window at the bottom edge. The work screen, the settings tab and the
// project home show it; the project home shows the status line of the home (docs/spec/external-sidebars.md#status-bar).
// The height is the chrome value statusbar-h.
func (s *Shell) statusBarHeight() float32 {
	return float32(s.options.Declared.ChromeNumber("statusbar-h", "px"))
}

// drawStatusBar draws the status bar at the bottom edge of the window: the name of the project, Card n for the content cards of the grid,
// the theme and the mode of the window separated by ·, and at the right the key hint of the settings, the key of core.settings.open in the key
// text of the platform, which is left out while that key is empty (docs/spec/external-sidebars.md#status-bar).
// Its texts are read when it draws.
func (s *Shell) drawStatusBar(c *ui.Context, width float32) {
	height := s.statusBarHeight()
	if height == 0 {
		return
	}
	// At the seam the plane above the bar shares its bottom line with the bar, as the stage shares the lines of the bars above it
	// (stageShare), so the bar draws no line of its own there.
	topLine := s.palette.BorderWidth
	if s.palette.Seam() {
		topLine = 0
	}
	if s.browsing || s.opened() == nil {
		s.drawHomeStatus(c, width, height, topLine)
		return
	}
	project := s.opened()
	theme := fmt.Sprint(s.settings.Value("theme"))
	mode := fmt.Sprint(s.settings.Value("mode"))
	s.statusBar(c, workStatusBar, width, height, topLine, func() {
		// The entry Home runs core.home.show, which shows the project home in the window (docs/spec/external-sidebars.md#status-bar).
		s.statusButton(c, "core.statusbar.home", "core.home.show", "홈", nil, s.palette.Fg2)
		s.statusText(c, "core.statusbar.project", project.Title, s.palette.Fg3)
		s.statusText(c, "core.statusbar.cards", fmt.Sprintf("카드 %d", s.statusCards()), s.palette.Fg3)
		s.statusText(c, "core.statusbar.theme", theme+" · "+mode, s.palette.Fg3)
		statusSpacer(c)
		if key := s.hintKeys["core.settings.open"]; key != "" {
			s.statusText(c, "", key+" 설정", s.palette.Fg3)
		}
	})
}

// workStatusBar and homeStatusBar are the declared element names of the status bar of the work screen and of the status line of the
// project home, which their groups carry as their labels.
const (
	workStatusBar = "core.statusbar"
	homeStatusBar = "core.home.status"
)

// statusCards is the number of cards of the grid without the four side names, which are not cards
// (docs/spec/external-sidebars.md#status-bar).
func (s *Shell) statusCards() int {
	count := 0
	for _, id := range s.planes.Cards() {
		if !slices.Contains(layout.WindowSides, id) {
			count++
		}
	}
	return count
}

// drawHomeStatus draws the status line of the project home: the number of projects, the number of open projects, the enabled and the
// installed plugins, the button back to the work screen while the window has one, and at the right the button + New window
// (docs/spec/external-sidebars.md#status-bar).
func (s *Shell) drawHomeStatus(c *ui.Context, width, height, topLine float32) {
	open := 0
	for _, project := range s.projects {
		if s.isOpen(project.ID) {
			open++
		}
	}
	enabled, installed := 0, 0
	for _, row := range s.pluginOperations.Status().Plugins {
		if row.Installed != nil {
			installed++
			if row.Installed.Enabled {
				enabled++
			}
		}
	}
	// Every text of the line is fg3, the color of .sbar of docs/design/settings-projects-plugins.html.
	fg3 := s.palette.Fg3
	s.statusBar(c, homeStatusBar, width, height, topLine, func() {
		s.statusText(c, "core.home.status.projects", fmt.Sprintf("프로젝트 %d", len(s.projects)), fg3)
		s.statusText(c, "", "·", fg3)
		s.statusText(c, "core.home.status.open", fmt.Sprintf("열림 %d", open), fg3)
		s.statusText(c, "core.home.status.plugins", fmt.Sprintf("플러그인 %d/%d", enabled, installed), fg3)
		if s.returnable() != nil {
			s.statusButton(c, "core.home.status.back", "core.home.back", "← 작업 화면으로", nil, s.palette.Fg2)
		}
		statusSpacer(c)
		s.statusButton(c, "core.home.status.new", "core.window.new", "+ 새 창", nil, s.palette.Fg2)
	})
}
