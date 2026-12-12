package workbench

import (
	"fmt"
	"slices"
	"strconv"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// statusBarHeight is the height of the status bar of the main window at the bottom edge. The work screen, the settings tab and the
// project home show it; the project home shows the status line of the home (docs/spec/external-sidebars.md#status-bar).
// The height is the chrome value statusbar-h.
func (s *Shell) statusBarHeight() float32 {
	return float32(s.options.Declared.ChromeNumber("statusbar-h", "px"))
}

// drawStatusBar draws the status bar at the bottom edge of the window, the bar workStatusBar of docs/spec/components/status.json: the name
// of the project, Card n for the content cards of the grid, the theme and the mode of the window separated by ·, and at the right the key
// hint of the settings, the key of core.settings.open in the key text of the platform, which is left out while that key is empty
// (docs/spec/external-sidebars.md#status-bar). On the project home it draws the status line homeStatusBar. Its values are read when it
// draws.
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
	layers, rooms := s.statusLayers()
	values := workStatusBarValues{
		project:     s.opened().Title,
		cards:       s.statusCards(),
		theme:       fmt.Sprint(s.settings.Value("theme")),
		mode:        fmt.Sprint(s.settings.Value("mode")),
		settingsKey: s.hintKeys["core.settings.open"],
		rooms:       rooms,
	}
	// The layer buttons take the room that the other items of the bar leave, in the steps of the overflow (docs/spec/plugins.md#layers,
	// Status bar overflow drawing).
	measure := s.statusMeasure(c)
	values.layers, s.statusFolds = drawnStatus(measure, width, statusOthers(measure, values), layers, rooms)
	values.folds = make([]workStatusBarFoldsItem, 0, len(s.statusFolds))
	for _, fold := range s.statusFolds {
		values.folds = append(values.folds, fold.item)
	}
	s.workStatusBar(c, width, height, topLine, values)
}

// statusOthers are the widths of the items of the work status bar other than its layer, fold and waiting buttons, in the order of the
// bar: the home button, the project while it has one, the cards, the theme, the spacer and the key hint while it has a key.
func statusOthers(m layerMeasure, values workStatusBarValues) []float32 {
	others := []float32{m.text("홈", m.mono)}
	if values.project != "" {
		others = append(others, m.text(values.project, m.mono))
	}
	others = append(others, m.text("카드 "+strconv.Itoa(values.cards), m.mono), m.text(values.theme+" · "+values.mode, m.mono), 0)
	if values.settingsKey != "" {
		others = append(others, m.text(values.settingsKey+" 설정", m.mono))
	}
	return others
}

// statusLayers returns the layer buttons of the status bar, one of each layer of the shown space that keeps a button of its own in the
// order of core.layers, with the declared icon of its plugin, which is empty for a plugin that declares none or is not loaded, and an empty
// title and activity while the layer has none, and the waiting button of each room of the idle layers (docs/spec/plugins.md#layers).
func (s *Shell) statusLayers() ([]workStatusBarLayersItem, []workStatusBarRoomsItem) {
	layers, folded := s.foldedStatus()
	rooms := make([]workStatusBarRoomsItem, 0, len(folded))
	for _, room := range folded {
		item := workStatusBarRoomsItem{count: len(room.Layers)}
		if room.Room != nil {
			item.room = *room.Room
		}
		rooms = append(rooms, item)
	}
	list := make([]workStatusBarLayersItem, 0, len(layers))
	for _, layer := range layers {
		item := workStatusBarLayersItem{tab: layer.Tab, plugin: layer.Plugin, shown: layer.Shown}
		if layer.Title != nil {
			item.title = *layer.Title
		}
		if layer.Activity != nil {
			item.activity = *layer.Activity
		}
		for _, plugin := range s.plugins {
			if plugin.ID == layer.Plugin {
				item.icon = plugin.Icon
				break
			}
		}
		list = append(list, item)
	}
	return list, rooms
}

// workStatusBarName and homeStatusBarName are the declared element names of the status bar of the work screen and of the status line of
// the project home, which the bars of status.json carry as the labels of their groups.
const (
	workStatusBarName = "core.statusbar"
	homeStatusBarName = "core.home.status"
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

// drawHomeStatus draws the status line of the project home, the bar homeStatusBar of docs/spec/components/status.json: the number of
// projects, the number of open projects, the enabled and the installed plugins, the button back to the work screen while the window has one,
// and at the right the button + New window (docs/spec/external-sidebars.md#status-bar).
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
	// The shell reads the plugin rows when it draws, so the counts are always read.
	s.homeStatusBar(c, width, height, topLine, homeStatusBarValues{
		projects:    len(s.projects),
		open:        open,
		enabled:     enabled,
		installed:   installed,
		pluginsRead: true,
		canReturn:   s.returnable() != nil,
	})
}
