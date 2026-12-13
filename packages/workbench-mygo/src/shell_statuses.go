package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"slices"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The statuses of the shell, as packages/workbench/core-exposure.js reads them from the drawn page.

// gridStatus is the value of the status core.grid.
type gridStatus struct {
	Fullscreen *string `json:"fullscreen"`
	Width      float64 `json:"width"`
	Height     float64 `json:"height"`
	Gap        float64 `json:"gap"`
	// Minimum is the least size of a content card, which the layout holds (docs/spec/groups.md#minimum-size).
	Minimum gridMinimum          `json:"minimum"`
	Plane   layout.Rect          `json:"plane"`
	Lines   map[string][]float64 `json:"lines"`
	// Cards holds the content cards and Groups the group cards, each in workbench order (docs/spec/groups.md#status-and-queries).
	Cards  []gridCardStatus      `json:"cards"`
	Groups []gridGroupCardStatus `json:"groups"`
	// Layers are the tabs of the layers without a home of the shown space, which no card holds, with the members of a tab of a card
	// (docs/spec/plugins.md#layers).
	Layers []gridTabStatus `json:"layers"`
}

// gridMinimum is the least size of a content card in core.grid.
type gridMinimum struct {
	Width  float64 `json:"width"`
	Height float64 `json:"height"`
}

// gridCardStatus is a card of core.grid.
type gridCardStatus struct {
	Fullscreen bool                                    `json:"fullscreen"`
	ID         string                                  `json:"id"`
	X          float64                                 `json:"x"`
	Y          float64                                 `json:"y"`
	W          float64                                 `json:"w"`
	H          float64                                 `json:"h"`
	C0         int                                     `json:"c0"`
	C1         int                                     `json:"c1"`
	R0         int                                     `json:"r0"`
	R1         int                                     `json:"r1"`
	Fixed      bool                                    `json:"fixed"`
	Width      *float64                                `json:"width"`
	Focused    bool                                    `json:"focused"`
	Pane       *int                                    `json:"pane"`
	Tabs       []gridTabStatus                         `json:"tabs"`
	Status     *string                                 `json:"status"`
	Notice     *gridCardNotice                         `json:"notice"`
	Active     *string                                 `json:"active"`
	Acts       map[string]any                          `json:"acts"`
	Sidebars   map[layout.Side]layout.PresentedSidebar `json:"sidebars"`
	// Parent is the group card that holds the card, null in the root level, and Leader whether it is the leader of its level
	// (docs/spec/groups.md#status-and-queries).
	Parent *string `json:"parent"`
	Leader bool    `json:"leader"`
	// Badge is the badge that the owner of its group put on its head, null without one (docs/spec/groups.md#owned-groups).
	Badge *CardBadge `json:"badge"`
}

// gridGroupCardStatus is a group card of core.grid: its drawn rectangle, the members of its level and its group record, and no tabs.
type gridGroupCardStatus struct {
	ID     string          `json:"id"`
	X      float64         `json:"x"`
	Y      float64         `json:"y"`
	W      float64         `json:"w"`
	H      float64         `json:"h"`
	Parent *string         `json:"parent"`
	Leader bool            `json:"leader"`
	Group  gridGroupStatus `json:"group"`
}

// gridGroupStatus is the group record of a group card of core.grid.
type gridGroupStatus struct {
	Name   string `json:"name"`
	Level  int    `json:"level"`
	Leader string `json:"leader"`
}

// gridTabStatus is a tab of a card of core.grid: the members of a layout tab, then its presentation members.
type gridTabStatus struct {
	layout.TabDescription
	Label    *string `json:"label"`
	Footer   *string `json:"footer"`
	Modified bool    `json:"modified"`
	Error    *string `json:"error"`
	// Program is the program state of the tab, null when it has none (docs/spec/program-state.md#status).
	Program *ProgramState `json:"program"`
	// Overlays are the tab overlays of the tab, [] when it has none (docs/spec/plugins.md#tab-overlays).
	Overlays []tabOverlayStatus `json:"overlays"`
	// Layer tells whether the tab is the tab of a layer, which its home card holds at its place (docs/spec/plugins.md#layers).
	Layer bool `json:"layer"`
	// Visible tells whether the person sees the tab now: the tab of a shown layer or the active tab of a drawn card.
	Visible bool `json:"visible"`
	// Notice is the shown notice of the card of the tab, null without one; a tab without a card has none (docs/spec/groups.md#status-and-queries).
	Notice *gridCardNotice `json:"notice"`
}

// cardTool is a tool of a card head of core.grid.
type cardTool struct {
	Enabled bool   `json:"enabled"`
	Hidden  bool   `json:"hidden"`
	Title   string `json:"title"`
}

// railStatus is the value of the status core.rail.
type railStatus struct {
	Path      string       `json:"path"`
	Groups    []railGroup  `json:"groups"`
	FocusMark *layout.Rect `json:"focusMark"`
}

// railLine is the distances of the rail outline.
type railLine struct{ pad, inset, radius float64 }

// railRead is the rail outline with the values it was computed from.
type railRead struct {
	rects   []layout.Rect
	line    railLine
	outline layout.Outline
}

// railGroup is the outline that binds a focused card with the window sidebars of its plugin.
type railGroup struct {
	layout.Outline
	Card     string        `json:"card"`
	Sidebars []string      `json:"sidebars"`
	Rects    []layout.Rect `json:"rects"`
}

// surfaceStatus is an entry of the status core.surfaces.
type surfaceStatus struct {
	Surface     string       `json:"surface"`
	Plugin      string       `json:"plugin"`
	Visible     bool         `json:"visible"`
	Dim         bool         `json:"dim"`
	Declared    *layout.Rect `json:"declared"`
	Applied     *layout.Rect `json:"applied"`
	Exposes     []string     `json:"exposes"`
	Status      any          `json:"status"`
	Placeholder *string      `json:"placeholder"`
	Composition *string      `json:"composition"`
	Kind        string       `json:"kind"`
	Sidebar     *string      `json:"sidebar"`
	Dialog      *dialogStart `json:"dialog"`
	State       string       `json:"state"`
}

// placeholderStatus is an entry of the status core.surfaces for a tab of a plugin that the window did not load: it has no surface,
// so it reports only its plugin, that it is visible and the reason of its placeholder.
type placeholderStatus struct {
	Surface     string  `json:"surface"`
	Plugin      string  `json:"plugin"`
	Visible     bool    `json:"visible"`
	Placeholder string  `json:"placeholder"`
	Composition *string `json:"composition"`
	Kind        string  `json:"kind"`
	Sidebar     *string `json:"sidebar"`
}

// optionalText returns the status member of a text that a surface may not have reported.
func optionalText(value string) *string {
	if value == "" {
		return nil
	}
	return &value
}

// planeOrigin is the origin of the plane in the window, where the last drawing put it on the device pixel grid (alignPlane).
func (s *Shell) planeOrigin() layout.Point {
	return layout.Point{X: s.planeBox.X, Y: s.planeBox.Y}
}

// projectStatus returns the stored record of a project with its open state.
func (s *Shell) projectStatus(record projectRecord) (map[string]any, error) {
	text, err := json.Marshal(record.Project)
	if err != nil {
		return nil, err
	}
	var status map[string]any
	if err := json.Unmarshal(text, &status); err != nil {
		return nil, err
	}
	// A record without a stored pin is not pinned; the status reports pinned false for it, the form that an unpin stores, as the page
	// does (docs/spec/projects.md#project-home).
	status["pinned"] = record.Pinned
	status["open"] = s.isOpen(record.ID)
	return status, nil
}

// cardFooterText is the text that the status line of a card shows: the footer that the active tab reported.
func (s *Shell) cardFooterText(data *layout.CardData) string {
	if data == nil || data.ActiveTab() == nil {
		return ""
	}
	if report := s.surfaces.reports[data.ActiveTab().ID]; report != nil {
		return report.Footer
	}
	return ""
}

// cardRect is the rectangle of a card on the plane: the whole plane for a fullscreen card, and the empty rectangle for every other
// card while one card is fullscreen, because those cards are hidden (the presented rectangles of packages/soksak/dist/dom.js).
func (s *Shell) cardRect(id string) (layout.Rect, bool) {
	if s.fullscreen == id {
		return layout.Rect{W: s.plane.Width(), H: s.plane.Height()}, true
	}
	rect, ok := s.planes.Rect(id)
	if ok && s.fullscreen != "" {
		// A fullscreen group card shows the cards inside it in its rectangle stretched onto the plane
		// (docs/spec/groups.md#card-commands-on-a-group-card).
		if shown, inside := s.planes.Fullscreen(s.fullscreen, layout.Rect{W: s.plane.Width(), H: s.plane.Height()})[id]; inside {
			return shown, true
		}
		return layout.Rect{}, true
	}
	return rect, ok
}

// cardActs is the state of the tools of the head that the last frame drew for a card, and nil for a card without a head.
func (s *Shell) cardActs(id string) map[string]any {
	fit, ok := s.heads[id]
	if !ok {
		return nil
	}
	acts := map[string]any{"fit": fit.Fit, "tools": fit.Tools, "overlays": fit.Overlays}
	tools := s.headTools(id)
	if s.isGroup(id) {
		tools = s.groupHeadTools(id)
	}
	kept := shownKept(fit, keptTools(tools))
	for _, tool := range tools {
		hidden := fit.Tools != "bar" && !keeps(kept, tool.Do)
		acts[tool.Status] = cardTool{Enabled: tool.Enabled, Hidden: hidden, Title: tool.Title}
	}
	return acts
}

// linePositions is where the lines of an axis stand in the plane, the positions that core.boundary.move takes.
func linePositions(plane *layout.Grid, axis layout.Axis) []float64 {
	lines := plane.Lines(axis)
	for line := range lines {
		lines[line] = plane.BoundaryPos(axis, line)
	}
	return lines
}

// gridState returns the value of core.grid, or nil without a plane.
func (s *Shell) gridState() (any, error) {
	if s.plane == nil {
		return nil, nil
	}
	// The plane is the rectangle of the plane in the window: the frame that drew it gave the grid the size of the plane (drawWork). A
	// frame that drew the settings tab or the project home in its place shows no plane, so the rectangle is empty.
	plane := layout.Rect{}
	if s.drawnPlaneShown() {
		origin := s.planeOrigin()
		plane = layout.Rect{X: origin.X, Y: origin.Y, W: s.plane.Width(), H: s.plane.Height()}
	}
	status := gridStatus{Width: s.plane.Width(), Height: s.plane.Height(), Gap: s.plane.Gap(),
		Minimum: gridMinimum{Width: s.plane.MinWidth(), Height: s.plane.MinHeight()}, Plane: plane,
		Lines: map[string][]float64{"x": linePositions(s.plane, "x"), "y": linePositions(s.plane, "y")}, Cards: []gridCardStatus{},
		Groups: []gridGroupCardStatus{}, Layers: []gridTabStatus{}}
	if s.fullscreen != "" {
		status.Fullscreen = &s.fullscreen
	}
	pane := 0
	// The content cards and the group cards, each in workbench order (docs/spec/groups.md#status-and-queries).
	for _, id := range s.planes.Cards() {
		card, _ := s.planes.Card(id) // silent: Cards lists cards of the space.
		rect, ok := s.cardRect(card.ID)
		if !ok {
			continue
		}
		var parent *string
		if holder := s.planes.Parent(card.ID); holder != "" {
			parent = &holder
		}
		leader, _ := s.planes.Leader(s.planes.Parent(card.ID)) // silent: a level without a leader has no card that leads it.
		if record, ok := s.planes.Group(card.ID); ok {
			status.Groups = append(status.Groups, gridGroupCardStatus{ID: card.ID, X: rect.X, Y: rect.Y, W: rect.W, H: rect.H, Parent: parent,
				Leader: leader == card.ID, Group: gridGroupStatus{Name: record.Name, Level: record.Level, Leader: record.Leader}})
			continue
		}
		data, err := layout.DecodeCardData(card.Data)
		if err != nil {
			return nil, fmt.Errorf("card %s: %w", card.ID, err)
		}
		notice := s.errors.cardNotice(card.ID)
		entry := gridCardStatus{Fullscreen: card.ID == s.fullscreen, ID: card.ID, X: rect.X, Y: rect.Y, W: rect.W, H: rect.H,
			C0: card.C0, C1: card.C1, R0: card.R0, R1: card.R1, Fixed: card.Fixed, Width: card.Width, Focused: card.ID == s.focused,
			Tabs: []gridTabStatus{}, Status: gridCardStatusText(s.cardFooterText(data), notice), Notice: gridNoticeOf(notice), Acts: s.cardActs(card.ID), Sidebars: map[layout.Side]layout.PresentedSidebar{},
			Parent: parent, Leader: leader == card.ID, Badge: s.CardBadgeOf(card.ID)}
		if data != nil {
			if entry.Sidebars, err = s.presentCard(card.ID, data, rect); err != nil {
				return nil, fmt.Errorf("card %s: %w", card.ID, err)
			}
		}
		// A fixed sidebar of the window has no card data and no status line, so its status is null.
		if s.sidebars.Holds(card.ID) {
			entry.Status = nil
		}
		if entry.Acts != nil {
			index := pane
			entry.Pane = &index
			pane++
		}
		if data != nil {
			active := data.ActiveTab()
			// The window shows the work screen and the arrangement shows the card, by the state of the window and not by what a frame
			// drew (docs/spec/plugins.md#layers).
			work := s.plane != nil && !s.browsing && s.opened() != nil && !s.settingsTabInFront()
			for _, tab := range data.TabList() {
				described := s.gridTab(data, tab)
				described.Notice = gridNoticeOf(notice)
				if mark := tab.Layer(); mark != nil {
					described.Layer, described.Visible = true, work && mark.Shown
				} else {
					described.Visible = work && s.shownFullscreen(card.ID) && active != nil && active.ID == tab.ID
				}
				entry.Tabs = append(entry.Tabs, described)
			}
			if active := data.ActiveTab(); active != nil {
				entry.Active = &active.ID
			}
		}
		status.Cards = append(status.Cards, entry)
	}
	// The window shows the work screen by the state of the window and not by what a frame drew.
	work := s.plane != nil && !s.browsing && s.opened() != nil && !s.settingsTabInFront()
	for _, tab := range s.looseLayers {
		// No card selects the tab of a layer without a home, so its description reads it from an empty card data.
		described := s.gridTab(&layout.CardData{}, tab)
		mark := tab.Layer()
		described.Layer, described.Visible = true, work && mark != nil && mark.Shown
		status.Layers = append(status.Layers, described)
	}
	return status, nil
}

// gridTab returns the entry of a tab of the card data with what its view reported.
func (s *Shell) gridTab(data *layout.CardData, tab layout.Tab) gridTabStatus {
	entry := gridTabStatus{TabDescription: s.describeTab(data, tab), Program: s.tabProgram(tab.ID),
		Overlays: s.tabOverlays(tab)}
	if report := s.surfaces.reports[tab.ID]; report != nil {
		entry.Label, entry.Footer, entry.Error = optionalText(report.Title), optionalText(report.Footer), optionalText(report.Error)
		entry.Modified = report.Modified
	}
	return entry
}

// layoutState returns the value of core.layout: the saved form of the space, or nil without a plane.
func (s *Shell) layoutState() (any, error) {
	project := s.opened()
	if s.plane == nil || project == nil {
		return nil, nil
	}
	if err := s.keepPlane(project); err != nil {
		return nil, err
	}
	space, err := layout.SpaceIn(&project.Project, project.ActiveSpaceID)
	if err != nil {
		return nil, err
	}
	// core.layout reports the stored form, whose tree holds the group cards as boxes (docs/spec/groups.md#status-and-queries).
	var kept map[string]json.RawMessage
	if err := json.Unmarshal(space.Layout, &kept); err != nil {
		return nil, err
	}
	return kept, nil
}

// railGroups returns the outline of the focused card with the window sidebars that the plugin of its tab chose.
func (s *Shell) railGroups() []railGroup {
	groups := []railGroup{}
	if s.plane == nil || s.browsing || s.fullscreen != "" {
		return groups
	}
	focused := s.focusedSurface()
	var sidebars []string
	// The four window sides in their order, as railSidebars of the page reads them (docs/spec/external-sidebars.md).
	for _, side := range layout.WindowSides {
		if _, plugin := s.sidebars.windowSet(side, focused); plugin != "" {
			if _, ok := s.findCard(side); ok {
				sidebars = append(sidebars, side)
			}
		}
	}
	if len(sidebars) == 0 {
		return groups
	}
	rects := make([]layout.Rect, 0, len(sidebars)+1)
	for _, id := range append([]string{s.focused}, sidebars...) {
		if rect, ok := s.planes.Rect(id); ok && rect.W > 0 && rect.H > 0 {
			rects = append(rects, rect)
		}
	}
	if len(rects) != len(sidebars)+1 {
		return groups
	}
	pad, inset := s.plane.Gap()/2, float64(s.palette.BorderWidth)/2
	radius := float64(s.palette.Radius)
	if radius != 0 {
		radius += pad - inset
	}
	line := railLine{pad: pad, inset: inset, radius: radius}
	if !slices.Equal(rects, s.railRead.rects) || line != s.railRead.line {
		s.railRead = railRead{rects: rects, line: line,
			outline: layout.ComputeOutline(rects, layout.OutlineOptions{Pad: &pad, Inset: &inset, Radius: &radius})}
	}
	return append(groups, railGroup{Outline: s.railRead.outline, Card: s.focused, Sidebars: sidebars, Rects: rects})
}

// focusMark returns the rectangle of the focus corners around the slot of the focused card, or nil while the setting shows no corners.
func (s *Shell) focusMark() *layout.Rect {
	if s.plane == nil || s.browsing || s.settings.Value("focusInd") != "corner" {
		return nil
	}
	card, ok := s.findCard(s.focused)
	if !ok || s.isGroup(s.focused) {
		return nil
	}
	data, err := s.readCard(card)
	if err != nil || data == nil || data.ActiveTab() == nil {
		return nil
	}
	rect, ok := s.cardRect(s.focused)
	if !ok {
		return nil
	}
	const out = 1 // The chrome metric focus-mark-t.
	edge := float64(s.palette.CardBorder())
	shrunkHead, shrunkFoot := cardRows(float32(rect.H-2*edge), s.metrics.headH, s.metrics.footH)
	head, foot := float64(shrunkHead), float64(shrunkFoot)
	return &layout.Rect{X: rect.X + edge - out, Y: rect.Y + edge + head - out, W: rect.W - 2*edge + 2*out, H: rect.H - 2*edge - head - foot + 2*out}
}

// railState returns the value of core.rail, or nil without a plane.
func (s *Shell) railState() any {
	if s.plane == nil {
		return nil
	}
	status := railStatus{Groups: s.railGroups(), FocusMark: s.focusMark()}
	for i, group := range status.Groups {
		if i > 0 {
			status.Path += " "
		}
		status.Path += group.Path
	}
	return status
}

// surfacesState returns the value of core.surfaces: each surface that the host holds, in the order the host took them, then the
// unloaded sections and the placeholder tabs of the plane.
func (s *Shell) surfacesState() ([]any, error) {
	placeholders, err := s.placeholderRows()
	if err != nil {
		return nil, err
	}
	status := make([]any, 0, len(s.surfaces.order)+len(placeholders))
	for _, id := range s.surfaces.order {
		held := s.surfaces.held[id]
		unit := s.units[held.tab.Plugin]
		box, visible := s.surfaces.drawn[id]
		if !visible {
			box = held.box
		}
		entry := surfaceStatus{Surface: id, Plugin: unit.ID, Visible: visible, Dim: s.surfaceDimmed(id), Declared: &box, Exposes: s.registry.EntriesOf(id),
			Status: s.surfacePhase(id), Composition: optionalText(unit.Declaration.Kind), Kind: "tab", State: s.surfaceMemoryState(id)}
		if applied, ok := s.surfaces.applied[id]; ok && visible {
			entry.Applied = &applied
		}
		if held.section != nil {
			// A section declares its own composition, independent of whether its plugin declares a tab surface.
			kind, err := held.compositionKind()
			if err != nil {
				return nil, err
			}
			entry.Composition = optionalText(kind)
			entry.Kind = "section"
			entry.Sidebar = &held.section.Sidebar
		}
		if held.dialog != nil {
			entry.Composition = optionalText("view")
			entry.Kind = "dialog"
			// A modal is a dialog surface of the host that shows the surface of its plugin (docs/spec/plugins.md#presentations).
			if held.dialog.Name == modalName {
				entry.Kind = "modal"
			}
			entry.Dialog = held.dialog
		}
		if held.overlay != nil {
			// A tab overlay covers its tab and is not a tab (docs/spec/plugins.md#tab-overlays).
			entry.Composition = optionalText("view")
			entry.Kind = "overlay"
		}
		if held.service {
			// A service is never seated, so it is listed hidden and without dimming (docs/spec/plugins.md#services).
			entry.Composition = optionalText("view")
			entry.Kind = "service"
			entry.Dim = false
		}
		status = append(status, entry)
	}
	for _, row := range s.unloadedSections() {
		status = append(status, row)
	}
	for _, row := range placeholders {
		status = append(status, row)
	}
	return status, nil
}

// unloadedSections returns the rows of the sections whose surfaces the memory saver unloaded: a section keeps its seat, so it stays in the
// list without a view.
func (s *Shell) unloadedSections() []surfaceStatus {
	var rows []surfaceStatus
	for _, seat := range s.seatsInOrder() {
		if s.surfaces.held[seat.SurfaceID] != nil || s.tabs == nil || !s.tabs.saver.Unloaded(seat.SurfaceID) {
			continue
		}
		rows = append(rows, surfaceStatus{Surface: seat.SurfaceID, Plugin: seat.Plugin, Declared: &layout.Rect{}, Exposes: s.registry.EntriesOf(seat.SurfaceID),
			Status: s.surfacePhase(seat.SurfaceID), Composition: optionalText("view"), Kind: "section", Sidebar: &seat.Sidebar, State: "unloaded"})
	}
	return rows
}

// surfaceMemoryState returns the state of a surface in the memory saver. A surface that the memory saver does not hold is loaded.
func (s *Shell) surfaceMemoryState(id string) string {
	if s.tabs != nil && s.tabs.saver != nil {
		if state := s.tabs.saver.State(id); state != "" {
			return state
		}
	}
	return "loaded"
}

// surfaceProgress is the phase of a surface with the reason of an error: its reported failure, or ready once the document of the
// view answered.
func (s *Shell) surfaceProgress(id string) (phase, reason string) {
	if reason, stopped := s.surfaces.stopped(id); stopped {
		return "error", reason
	}
	if report := s.surfaces.reports[id]; report != nil && report.Error != "" {
		return "error", report.Error
	}
	// A spec surface has no view: it is ready once its spec mounted (docs/spec/spec-renderer.md).
	if s.surfaces.views[id] != nil || s.specMountedSurface(id) {
		return "ready", ""
	}
	return "loading", ""
}

// surfacePhase is the page status of a surface, `{phase, error}` (docs/spec/exposure.md): the error is the reason of a failure, and
// null while the surface has none.
func (s *Shell) surfacePhase(id string) map[string]any {
	phase, reason := s.surfaceProgress(id)
	if phase == "error" {
		return map[string]any{"phase": phase, "error": reason}
	}
	return map[string]any{"phase": phase, "error": nil}
}

// sectionProgress is the state of a section surface in core.sidebars. A section is mounted once its view answered, or once its spec
// surface mounted for a section of a spec composition, which has no view (docs/spec/spec-renderer.md#seats-without-a-view), and a view
// that stopped is no longer mounted. A section without a surface has no phase.
func (s *Shell) sectionProgress(id string) SectionProgress {
	if s.surfaces.held[id] == nil {
		return SectionProgress{}
	}
	phase, reason := s.surfaceProgress(id)
	_, stopped := s.surfaces.stopped(id)
	mounted := (s.surfaces.views[id] != nil || s.specMountedSurface(id)) && !stopped
	return SectionProgress{Mounted: mounted, Phase: &phase, Error: nullable(reason)}
}

// registerStatuses adds the statuses of the shell.
func (s *Shell) registerStatuses() {
	s.registry.Status("core.plugin.open-calls", func() any { return s.processes.openCalls() })
	s.registry.Status("core.plugin.losses", func() any { return s.processes.lossList() })
	s.registry.Status("core.plugin.views", func() any { return s.processes.viewList() })
	s.registry.Status("core.verify", s.verifyStatus)
	s.registry.Status("core.projects", func() any {
		status := make([]map[string]any, 0, len(s.projects))
		for _, project := range s.projects {
			entry, err := s.projectStatus(project)
			if err != nil {
				s.fail(err)
				continue
			}
			status = append(status, entry)
		}
		return status
	})
	s.registry.Status("core.project", func() any {
		project := s.opened()
		if project == nil || s.browsing {
			return nil
		}
		entry, err := s.projectStatus(*project)
		if err != nil {
			s.fail(err)
			return nil
		}
		return entry
	})
	s.registry.Status("core.activity", func() any { return s.activityState() })
	s.registry.Status("core.layout", func() any {
		value, err := s.layoutState()
		if err != nil {
			s.fail(err)
			return nil
		}
		return value
	})
	s.registry.Status("core.grid", func() any {
		value, err := s.gridState()
		if err != nil {
			s.fail(err)
			return nil
		}
		return value
	})
	s.registry.Status("core.surfaces", func() any {
		value, err := s.surfacesState()
		if err != nil {
			s.fail(err)
			return nil
		}
		return value
	})
	s.registry.Status("core.chrome", func() any {
		return map[string]any{"controlsWidth": math.Max(0, float64(s.controlsWidth)), "projectTabs": s.projectTabsPlace()}
	})
	s.registry.Status("core.rail", func() any { return s.railState() })
	s.registry.Status("core.window.close", func() any { return s.closeStatus() })
	s.registry.Status("core.window.workbench", func() any {
		window, err := s.windowView()
		if err != nil {
			s.failWindowRead(err)
			return nil
		}
		ready, visibility := "loading", "hidden"
		if s.drawn {
			ready = "complete"
		}
		if window.Visible {
			visibility = "visible"
		}
		return map[string]any{"start": s.events.Start(), "startedAt": float64(s.events.StartedAt().UnixMilli()), "readyState": ready,
			"visibility": visibility, "scheme": s.settings.Scheme(), "background": s.dialogOpen(),
			"scale": window.Scale, "width": window.Width, "height": window.Height}
	})
	s.registry.Status("core.workbench.audit", func() any {
		tree, err := s.options.Elements.ElementTree()
		if err != nil {
			s.fail(err)
			return nil
		}
		return map[string]any{"unbound": Audit(tree)}
	})
	var declaration struct {
		Themes json.RawMessage `json:"themes"`
	}
	if err := json.Unmarshal(workbenchFile, &declaration); err != nil {
		s.fail(fmt.Errorf("workbench.json: %w", err))
		return
	}
	s.registry.Status("core.themes", func() any { return declaration.Themes })
}

// closeStatus is the value of core.window.close: the step that the close of the window waits for, and in the step commands the
// names of the commands up to the close mark that have not answered, in their start order (docs/spec/exposure.md).
func (s *Shell) closeStatus() map[string]any {
	commands := []string{}
	if s.closeStep == "commands" {
		numbers := slices.Sorted(maps.Keys(s.answering))
		for _, number := range numbers {
			if number <= s.closeMark {
				commands = append(commands, s.answering[number])
			}
		}
	}
	var step any
	if s.closeStep != "" {
		step = s.closeStep
	}
	return map[string]any{"step": step, "commands": commands}
}

// gridCardNotice is the notice of a card that core.grid reports: the id, kind and title of the shown notice (docs/spec/notifications.md#notices).
type gridCardNotice struct {
	ID    string `json:"id"`
	Kind  string `json:"kind"`
	Title string `json:"title"`
}

// gridCardStatusText is the status of a card in core.grid: null while its notice shows, else its footer text.
func gridCardStatusText(text string, notice *errorToast) *string {
	if notice != nil {
		return nil
	}
	return &text
}

// gridNoticeOf is the notice of a card in core.grid, or null when the card has none.
func gridNoticeOf(toast *errorToast) *gridCardNotice {
	if toast == nil {
		return nil
	}
	return &gridCardNotice{ID: toast.id, Kind: toast.kind, Title: toast.title}
}
