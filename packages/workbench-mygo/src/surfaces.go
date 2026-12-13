package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The view surfaces of a window. A view is a native web view of the host that stands in the slot of a card. The workbench of
// the page places them through record.place of packages/workbench/host.js; this file holds the same order of host calls: the
// composition of each new surface, syncSurfaces with the rectangles of the frame, a frame that shows the native view element,
// and presentSurfaces (docs/spec/native-surfaces.md#view-surfaces).

// surfaceOrder is the order of the host calls of a placement.
const surfaceOrder = "surfaces"

// surfaceNames are the core names that a view holds in its document (packages/plugin-api/surface-document.js): the base statuses and commands.
var surfaceNames = map[string]bool{"core.surface.document": true, "core.surface.input": true, "core.surface.hit": true, "core.surface.clock": true}

// frameElements are the elements of the frames that the view bridge draws in view documents: modal controls and the layer head.
var frameElements = map[string]bool{"core.modal.place": true, "core.modal.places": true, "core.modal.close": true,
	"core.layer.chip": true, "core.layer.move": true, "core.layer.resize": true, "core.layer.home": true, "core.layer.hide": true, "core.layer.off": true,
	"core.tab.overlay": true}

// layerFrameElements are the elements of the layer head, which core registers for the view that draws them with
// core.exposure.register; a surface does not register them itself (packages/plugin-api/surface-document.js).
var layerFrameElements = map[string]bool{"core.layer.chip": true, "core.layer.move": true, "core.layer.resize": true, "core.layer.home": true,
	"core.tab.overlay": true, "core.layer.hide": true, "core.layer.off": true}

// surfaceDeclaration is the composition of a view that the page of the view reads.
type surfaceDeclaration struct {
	Kind     string            `json:"kind"`
	Regions  []json.RawMessage `json:"regions"`
	Overlays []string          `json:"overlays"`
}

// Exposes are the exposure entries of a plugin by kind.
type Exposes struct {
	Status   []json.RawMessage `json:"status"`
	Commands []json.RawMessage `json:"commands"`
	Element  []json.RawMessage `json:"element"`
}

// installedUnit is what the surfaces read of an installed plugin.
type installedUnit struct {
	ID string
	// Composition is the surface composition of plugin.json as it stands there, and nil for a plugin without a view.
	Composition json.RawMessage
	Declaration surfaceDeclaration
	Exposes     Exposes
	Diagnostics json.RawMessage
	Sidecars    []string
	// Plugins are the ids of the loaded plugins whose packages plugin.json lists in dependencies; a view of the plugin follows their declared statuses
	// (docs/spec/plugins.md#pluginjson).
	Plugins []string
	// Settings holds the local name of each setting.
	Settings []string
	// Menu tells whether the plugin declares surface.menu, and Unload holds its surface.unload.
	Menu   bool
	Unload *surfaceUnload
	// Data holds the project data keys that the plugin declares.
	Data map[string]dataDeclaration
	// Drop is the command that surface.drop names, and empty for a plugin that takes no files.
	Drop string
	// Programs holds the programs member of plugin.json as it stands there, which the view sync request declares (docs/spec/native-surfaces.md#program-runs).
	Programs json.RawMessage
	// Accounts is the member accounts of plugin.json, and nil for a plugin without accounts (docs/spec/plugins.md#accounts).
	Accounts *accountsDeclaration
	// Program is the status that carries the program state of the tabs of the plugin, "" when it declares none (docs/spec/program-state.md).
	Program string
	// Opens holds the extensions of surface.opens, and Background the background declaration, or nil.
	Opens      []string
	Background *BackgroundDeclaration
	// Sessions tells whether the plugin declares sessions, which its surfaces open as owned sessions (docs/spec/plugins.md#owned-sessions).
	Sessions bool
	// Activity holds the names of the statuses that declare activity, which the activity of each tab of the plugin follows
	// (docs/spec/activity.md).
	Activity []string
	// Dialogs holds the declaration of each dialog that the plugin declares (docs/spec/plugins.md#dialogs).
	Dialogs map[string]dialogDeclaration
	// Service is the service that the plugin declares, and nil for a plugin without one (docs/spec/plugins.md#services).
	Service *serviceDeclaration
	// Modal tells that surface.presentations holds modal (docs/spec/plugins.md#presentations).
	Modal bool
	// Layer tells that surface.presentations holds layer (docs/spec/plugins.md#layers).
	Layer bool
	// Icon is the icon of plugin.json, which the view of a tab of the plugin receives as its start value icon, and empty for a plugin
	// without one (docs/spec/native-surfaces.md#view-surfaces).
	Icon string
	// Folder is the folder of the installed plugin release, and UI the entries of ui.surfaces, whose spec files a spec surface reads
	// (docs/spec/plugin-ui.md#declaration).
	Folder string
	UI     map[string]specUIDeclaration
}

// serviceDeclaration is the declaration service of plugin.json: the page of the view without presentation.
type serviceDeclaration struct {
	Page string `json:"page"`
}

// dialogDeclaration is the declaration of a dialog: its page and the regions of its composition, nil without regions.
type dialogDeclaration struct {
	Page    string          `json:"page"`
	Regions json.RawMessage `json:"regions,omitempty"`
}

// surfaceUnload is the declaration surface.unload of a plugin.
type surfaceUnload struct {
	Format   json.RawMessage `json:"format"`
	MaxBytes int             `json:"maxBytes"`
}

// readSurfaceUnits reads the plugins of the document of the installed plugins.
func readSurfaceUnits(document []byte) (map[string]*installedUnit, error) {
	var read struct {
		Error   *string `json:"error"`
		Plugins []struct {
			ID          string          `json:"id"`
			Package     string          `json:"package"`
			Diagnostics json.RawMessage `json:"diagnostics"`
			Folder      string          `json:"folder"`
			Manifest    struct {
				UI *struct {
					Surfaces map[string]specUIDeclaration `json:"surfaces"`
				} `json:"ui"`
				Surface *struct {
					Composition json.RawMessage `json:"composition"`
					Menu        json.RawMessage `json:"menu"`
					Unload      *surfaceUnload  `json:"unload"`
					Drop        string          `json:"drop"`
					Program     string          `json:"program"`
					// Presentations are the presentations of the surface (docs/spec/plugins.md#presentations).
					Presentations []string `json:"presentations"`
					Opens         struct {
						Extensions []string `json:"extensions"`
					} `json:"opens"`
				} `json:"surface"`
				Background   *BackgroundDeclaration       `json:"background"`
				Sessions     bool                         `json:"sessions"`
				Programs     json.RawMessage              `json:"programs"`
				Accounts     *accountsDeclaration         `json:"accounts"`
				Exposes      json.RawMessage              `json:"exposes"`
				Dependencies map[string]any               `json:"dependencies"`
				Settings     json.RawMessage              `json:"settings"`
				Data         map[string]dataDeclaration   `json:"data"`
				Dialogs      map[string]dialogDeclaration `json:"dialogs"`
				Service      *serviceDeclaration          `json:"service"`
				Icon         string                       `json:"icon"`
			} `json:"manifest"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal(document, &read); err != nil {
		return nil, fmt.Errorf("installed plugins: %w", err)
	}
	if read.Error != nil {
		return nil, fmt.Errorf("installed plugins: %s", *read.Error)
	}
	units := make(map[string]*installedUnit, len(read.Plugins))
	// ids holds the plugin id of each package: a dependency names the package of a plugin, and the view calls name its plugin id
	// (docs/spec/plugins.md#pluginjson).
	ids := make(map[string]string, len(read.Plugins))
	for _, plugin := range read.Plugins {
		units[plugin.ID] = &installedUnit{ID: plugin.ID, Diagnostics: plugin.Diagnostics}
		ids[plugin.Package] = plugin.ID
	}
	for _, plugin := range read.Plugins {
		unit := units[plugin.ID]
		unit.Data = plugin.Manifest.Data
		unit.Background = plugin.Manifest.Background
		unit.Sessions = plugin.Manifest.Sessions
		unit.Programs = plugin.Manifest.Programs
		unit.Accounts = plugin.Manifest.Accounts
		unit.Service = plugin.Manifest.Service
		unit.Icon = plugin.Manifest.Icon
		unit.Folder = plugin.Folder
		if plugin.Manifest.UI != nil {
			unit.UI = plugin.Manifest.UI.Surfaces
		}
		for name, dialog := range plugin.Manifest.Dialogs {
			if unit.Dialogs == nil {
				unit.Dialogs = map[string]dialogDeclaration{}
			}
			unit.Dialogs[name] = dialog
		}
		if plugin.Manifest.Surface != nil {
			unit.Opens = plugin.Manifest.Surface.Opens.Extensions
		}
		// The settings of a unit are the local keys of the keyed items of its settings pages (docs/spec/plugins.md#settings-declarations).
		pages, err := readPages(plugin.ID, plugin.Manifest.Settings)
		if err != nil {
			return nil, err
		}
		definitions, err := pluginSettingDefinitions(plugin.ID, pages)
		if err != nil {
			return nil, err
		}
		for _, definition := range definitions {
			unit.Settings = append(unit.Settings, strings.TrimPrefix(definition.Key, plugin.ID+"."))
		}
		for name := range plugin.Manifest.Dependencies {
			if id, found := ids[name]; found {
				unit.Plugins = append(unit.Plugins, id)
			} else {
				unit.Sidecars = append(unit.Sidecars, name)
			}
		}
		if len(plugin.Manifest.Exposes) > 0 {
			if err := json.Unmarshal(plugin.Manifest.Exposes, &unit.Exposes); err != nil {
				return nil, fmt.Errorf("plugin %s exposes: %w", plugin.ID, err)
			}
		}
		if len(plugin.Diagnostics) > 0 {
			var diagnostics struct {
				Exposes Exposes `json:"exposes"`
			}
			if err := json.Unmarshal(plugin.Diagnostics, &diagnostics); err != nil {
				return nil, fmt.Errorf("plugin %s diagnostics: %w", plugin.ID, err)
			}
			unit.Exposes.Status = append(unit.Exposes.Status, diagnostics.Exposes.Status...)
			unit.Exposes.Commands = append(unit.Exposes.Commands, diagnostics.Exposes.Commands...)
			unit.Exposes.Element = append(unit.Exposes.Element, diagnostics.Exposes.Element...)
		}
		activity, err := readActivityStatuses(plugin.ID, unit.Exposes.Status)
		if err != nil {
			return nil, err
		}
		unit.Activity = activity
		if plugin.Manifest.Surface == nil || len(plugin.Manifest.Surface.Composition) == 0 {
			continue
		}
		if err := json.Unmarshal(plugin.Manifest.Surface.Composition, &unit.Declaration); err != nil {
			return nil, fmt.Errorf("plugin %s composition: %w", plugin.ID, err)
		}
		// A spec composition is held as the composition of its tabs too: the host draws no view for it, and the window draws its tree.
		if unit.Declaration.Kind == "view" || unit.Declaration.Kind == "spec" {
			unit.Composition = plugin.Manifest.Surface.Composition
		}
		unit.Menu = len(plugin.Manifest.Surface.Menu) > 0
		unit.Unload = plugin.Manifest.Surface.Unload
		unit.Drop = plugin.Manifest.Surface.Drop
		unit.Program = plugin.Manifest.Surface.Program
		unit.Modal = slices.Contains(plugin.Manifest.Surface.Presentations, "modal")
		unit.Layer = slices.Contains(plugin.Manifest.Surface.Presentations, "layer")
	}
	return units, nil
}

// heldSurface is a surface that the host holds for this window.
type heldSurface struct {
	// tab is the tab of the surface. A section surface has a tab of its id and its plugin only.
	tab         layout.Tab
	composition json.RawMessage
	box         layout.Rect
	// project is the project of the window that holds the surface, and nil for a window without a project.
	project *projectStart
	// owner is the project whose layout holds the surface.
	owner string
	// section is the start value of a section surface, and nil for the surface of a tab.
	section *sectionStart
	// dialog is the start value of a dialog surface, and nil for the surface of a tab or a section (docs/spec/plugins.md#dialogs).
	dialog *dialogStart
	// service tells that the surface is the service of its plugin, which no frame seats (docs/spec/plugins.md#services).
	service bool
	// overlay names the tab that a tab overlay covers and the overlay, and is nil for any other surface (docs/spec/plugins.md#tab-overlays).
	overlay *overlayStart
	// unload is the declaration of unload of a section surface.
	unload *surfaceUnload
	// declared tells that the host took its composition, and hosted that a placement that held it finished, so the host holds its
	// view.
	declared bool
	hosted   bool
}

// compositionKind returns the kind of the declared composition of the surface, view or spec.
func (held *heldSurface) compositionKind() (string, error) {
	var composition struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(held.composition, &composition); err != nil {
		return "", fmt.Errorf("the composition of surface %s: %w", held.tab.ID, err)
	}
	return composition.Kind, nil
}

// startIcon returns the start value icon of the view of the surface: the icon of the plugin unit for the view of a tab, and nil for a
// section, a dialog, a modal included, a service, a tab overlay and a tab of a plugin without an icon, because only a tab becomes a layer,
// whose head draws the icon (docs/spec/native-surfaces.md#view-surfaces).
func (held *heldSurface) startIcon(unit *installedUnit) any {
	if held.section != nil || held.dialog != nil || held.service || held.overlay != nil || unit.Icon == "" {
		return nil
	}
	return unit.Icon
}

// sectionStart is the start value section of a section surface. A section of a window sidebar has no card.
type sectionStart struct {
	ID      string  `json:"id"`
	Sidebar string  `json:"sidebar"`
	Card    *string `json:"card"`
}

// dialogStart is the start value dialog of a dialog surface: the name of the dialog and the surface of the view that opened it.
type dialogStart struct {
	Name   string `json:"name"`
	Opener string `json:"opener"`
}

// projectStart is the project of the start values of a view.
type projectStart struct {
	ID   string `json:"id"`
	Root string `json:"root"`
}

// surfaceState is the placement state of a window.
type surfaceState struct {
	// withdrawing tells that a wait for the surfaces runs to withdraw the error of a failed placement, and closed that the window ended.
	withdrawing bool
	closed      bool
	// layoutFault tells that the next placement fails once (diagnostics.layout.fail).
	layoutFault bool
	held        map[string]*heldSurface
	order       []string
	// drawn holds the tabs that the current frame seats, with their boxes in window coordinates.
	drawn map[string]layout.Rect
	// seated holds the seats of the section surfaces of the sidebars of the current frame, drawnPlane is the plane that the frame drew,
	// and drawnHome tells that the frame drew the project home instead.
	seated    map[string]SidebarSeat
	seatBoxes map[string]ui.Rect
	// behindDialog are the native views of the frame that wait to draw over the blurred workbench.
	behindDialog []viewBehindDialog
	drawnPlane   *layout.Grid
	drawnHome    bool
	// placeholderErrors holds the places of the error placeholders that the current frame draws, and shownPlaceholderErrors those that
	// the error display shows, so a frame that draws the plane withdraws the error of a placeholder that it no longer draws
	// (docs/spec/plugins.md#plugins-that-are-not-loaded).
	placeholderErrors      map[string]bool
	shownPlaceholderErrors map[string]bool
	// dataWrites counts the writes of project data of each project that the store has not answered.
	dataWrites map[string]int
	// pluginData holds the plugin keys of the last snapshot by plugin and key, pluginDataError the error of a refused
	// plugin-data.json, and pluginWrites the writes of plugin keys that the store has not answered (docs/spec/plugins.md#plugin-data).
	pluginData      map[string]map[string]json.RawMessage
	pluginDataError *string
	pluginWrites    int
	// placed is the lines of the last request, titlebar the title bar height of the window, which the last request gave or the
	// start read (adopt), and running tells that a placement has not finished. Before the start, and while the window showed no
	// title bar at the start, titlebar is 0 and no frame places for the first row alone.
	placed   []surfaceLine
	titlebar float32
	// row is the height of the first row that the current frame draws. A placement gives it, also one that the answer of a running
	// placement makes after the frame, when the frame factor may have changed since: the title bar shows with the frame that drew the
	// row (docs/spec/native-surfaces.md#title-bar-height).
	row     float32
	running bool
	// going tells that the last placement belongs to a run.
	going bool
	views map[string]*viewState
	// sources holds the view source of each surface on which the host mounted a view, from view-source-registered until
	// view-source-ended, and mounts the requests that wait for the mount of a surface whose placement has not finished.
	sources map[string]viewSource
	mounts  map[string][]func(MountedView, bool, error)
	reports map[string]*tabReport
	// failed holds the reason of each view that stopped its restarts.
	failed map[string]string
	// command is the id of the last command request to a view, and compositionRevision the last composition revision that a view
	// placed.
	command             uint64
	compositionRevision uint64
	// commits holds the answers of the commits that wait for a placement, and placing those of the placement that runs.
	commits, placing []func(err error)
	// documents holds the names of the document regions that each surface attached and has not detached.
	documents map[string]map[string]bool
	// detaching holds the surfaces whose image detach was pending when the workbench started, and detachFailed the failure of each
	// one whose detach failed. Neither is placed nor opens a background session (docs/spec/sidecars.md).
	detaching    map[string]bool
	detachFailed map[string]string
	// sessions holds the stored session that the next attaches of a tab restore.
	sessions map[string]*storedSession
	// latest is the record of the last placement, answered the record of the last placement that the host answered, and sequence
	// the number of the last record.
	latest, answered *VerifyRecord
	// placedAt is when the last placement started.
	placedAt time.Time
	sequence int
	// moved tells that a frame drew other lines than the running placement. The host presents a frame after the one that asked for
	// the placement, and the elements of that frame place the views (docs/spec/hosts.md#native-views), so its answer states where
	// lines stand that the placement did not declare, and the frame after the answer places what the window draws.
	moved bool
	// opened is the layout transaction that a frame opened for the lines it drew, which no preparation has taken over yet, and 0
	// without one (openLayout).
	opened uint64
	// cancelling is the number of cancels of opened layouts that the host has not answered, and afterCancel tells that a frame drew
	// other lines meanwhile, which the frame after the last answer places (placeSurfaces).
	cancelling  int
	afterCancel bool
	// applied holds where the host applied each visible surface, in window coordinates.
	applied map[string]layout.Rect
	// controls is the area of the window buttons that the host answered, and failure the error of the last placement.
	controls *layout.Rect
	failure  *string
}

// holdDetaching holds the surfaces that the host names at the start of the workbench.
func (s *surfaceState) holdDetaching(surfaces []string) {
	for _, id := range surfaces {
		s.detaching[id] = true
	}
}

// detachHeld tells whether the image detach of the surface id is pending or failed.
func (s *surfaceState) detachHeld(id string) bool {
	_, failed := s.detachFailed[id]
	return s.detaching[id] || failed
}

// stopped returns the reason that keeps the surface id down: its view stopped its restarts, or its image detach failed.
func (s *surfaceState) stopped(id string) (string, bool) {
	if reason, failed := s.failed[id]; failed {
		return reason, true
	}
	reason, failed := s.detachFailed[id]
	return reason, failed
}

// imageDetachEnded applies the event image-detach-ended. An end of a surface that the start did not hold belongs to no surface of
// this workbench.
func (s *Shell) imageDetachEnded(data []any) {
	if len(data) != 1 {
		s.fail(fmt.Errorf("invalid image-detach-ended event: %v", data))
		return
	}
	ended, err := decode[struct {
		Surface string  `json:"surface"`
		Error   *string `json:"error"`
	}](data[0])
	if err != nil || ended.Surface == "" || (ended.Error != nil && *ended.Error == "") {
		s.fail(fmt.Errorf("invalid image-detach-ended event: %v", data[0]))
		return
	}
	if !s.surfaces.detaching[ended.Surface] {
		return
	}
	delete(s.surfaces.detaching, ended.Surface)
	if ended.Error != nil {
		s.surfaces.detachFailed[ended.Surface] = *ended.Error
	}
	s.tabsSettled()
	s.options.Invalidate()
}

// storedSession is the stored session of a tab while its regions attach: the interactionState of each region that has not restored it.
type storedSession struct {
	states  map[string]string
	history bool
	read    bool
	waiting []func()
}

func newSurfaceState() surfaceState {
	return surfaceState{held: map[string]*heldSurface{}, drawn: map[string]layout.Rect{}, applied: map[string]layout.Rect{}, seated: map[string]SidebarSeat{}, seatBoxes: map[string]ui.Rect{},
		views: map[string]*viewState{}, sources: map[string]viewSource{}, mounts: map[string][]func(MountedView, bool, error){}, reports: map[string]*tabReport{}, failed: map[string]string{}, documents: map[string]map[string]bool{},
		detaching: map[string]bool{}, detachFailed: map[string]string{}, sessions: map[string]*storedSession{}, dataWrites: map[string]int{},
		placeholderErrors: map[string]bool{}, shownPlaceholderErrors: map[string]bool{}}
}

// drawSeat draws the slot of a card: the native view of its active tab. box is the slot in window coordinates.
func (s *Shell) drawSeat(c *ui.Context, tab layout.Tab, box layout.Rect) {
	unit := s.units[tab.Plugin]
	switch {
	case unit == nil:
		s.drawPluginPlaceholder(c, tab)
		return
	case unit.Composition == nil:
		s.surfaceStateText(c, tab.Plugin+" 플러그인에는 화면이 없습니다.")
		return
	}
	// A stored tab whose params do not match the declaration of its plugin is the placeholder params and holds no view.
	if problem := s.storedParamsProblem(tab); problem != "" {
		s.drawErrorPlaceholder(c, tab, problem)
		return
	}
	// A surface whose image detach is pending is not placed, so the host creates no view for it.
	if s.surfaces.detaching[tab.ID] {
		return
	}
	// A stopped surface keeps a state label; the status row of its card shows the reason in the error toast.
	if _, stopped := s.surfaces.stopped(tab.ID); stopped {
		s.surfaceStateText(c, "열 수 없음")
		return
	}
	// The shown overlay of the tab takes the seat of the tab (docs/spec/plugins.md#tab-overlays).
	if name := s.shownOverlay(tab); name != "" {
		s.standOverlay(c, tab, name, unit, box)
		return
	}
	s.standSurface(c, &heldSurface{tab: tab, composition: unit.Composition, box: box}, box)
}

// DrawSectionSeat draws the seat of a section, as the sidebars of the window draw it (drawSectionSeat).
func (s *Shell) DrawSectionSeat(c *ui.Context, seat SidebarSeat) {
	s.drawSectionSeat(c, seat)
}

// SeatBox returns the box of the seat of the section surface id that the current frame drew, in window coordinates.
func (s *Shell) SeatBox(id string) (layout.Rect, bool) {
	box, ok := s.surfaces.drawn[id]
	return box, ok
}

// drawSectionSeat draws the body of a section: the native view of its section surface. A seat that is not visible keeps its surface
// hidden, and a section that was never visible has none.
func (s *Shell) drawSectionSeat(c *ui.Context, seat SidebarSeat) {
	s.surfaces.seated[seat.SurfaceID] = seat
	if reason, stopped := s.surfaces.failed[seat.SurfaceID]; stopped {
		if seat.Visible {
			s.errors.Show("surface "+seat.SurfaceID, reason, "")
			s.surfaceStateText(c, "열 수 없음")
		}
		return
	}
	start := &sectionStart{ID: seat.Section, Sidebar: seat.Sidebar}
	if card, _, ok := strings.Cut(seat.Sidebar, ":"); ok {
		start.Card = &card
	}
	surface := &heldSurface{tab: layout.Tab{ID: seat.SurfaceID, Plugin: seat.Plugin}, composition: seat.Composition, box: seat.Box, section: start, unload: seat.Unload}
	// Every section of a set has its surface: a folded section and a section of an unselected tab keep it hidden. A hidden section that
	// the memory saver unloaded has none until it is shown (docs/spec/plugins.md#memory-saver).
	if !seat.Visible {
		if s.tabs == nil || !s.tabs.saver.Unloaded(seat.SurfaceID) {
			s.holdSurface(surface)
		}
		return
	}
	s.standSurface(c, surface, seat.Box)
}

// holdSurface makes the host hold a new surface from the next placement.
func (s *Shell) holdSurface(surface *heldSurface) {
	id := surface.tab.ID
	if s.surfaces.held[id] != nil {
		return
	}
	project := s.opened()
	if project != nil {
		surface.project = &projectStart{ID: project.ID, Root: project.Root}
		// A surface drawn in the plane belongs to the shown project, and a hidden one names the project of its layout.
		if surface.owner == "" {
			surface.owner = project.ID
		}
	}
	s.surfaces.held[id] = surface
	s.surfaces.order = append(s.surfaces.order, id)
	s.mountSpec(surface)
}

// standSurface seats a surface in the frame at box, in window coordinates, and draws its native view. The host holds a new surface
// from the next placement.
func (s *Shell) standSurface(c *ui.Context, surface *heldSurface, box layout.Rect) {
	// A surface declaration names the frame on the backing grid, independently
	// of the later native placement answer. Keep the stored plane fractional.
	window, err := s.windowView()
	if err != nil {
		s.failWindowRead(err)
		return
	}
	if _, err := layout.DeviceGridSize(0, window.Scale); err != nil {
		s.fail(err)
		return
	}
	box = DevicePixels(box, window.Scale)
	id := surface.tab.ID
	s.surfaces.drawn[id] = box
	s.holdSurface(surface)
	surfaceSlot(c, id, func() {
		// A spec surface is drawn by the window from its tree with the generated components, and has no view.
		if s.drawSpec(c, id) {
			return
		}
		if view, key, ok := s.options.Element(id); ok {
			// The framework rounds each edge of a native view to the nearest device pixel, as it does for an edge that it paints, so a
			// view and the lines beside it share their device pixels at any place of the plane.
			width, height := float32(box.W), float32(box.H)
			if s.dialogOpen() {
				// A hole paints only outside a blurred element, so the view stands over the blurred workbench in the same place.
				surfaceRoom(c, width, height)
				s.surfaces.behindDialog = append(s.surfaces.behindDialog, viewBehindDialog{view, key, box, width, height})
				return
			}
			surfaceView(c, view, key, width, height, func(ev ui.InputEvent) {
				// A press reaches the content here while the host holds the views of a placement out of the pointer.
				if ev.Kind == ui.InputPointerDown {
					s.pressSurface(id)
				}
			})
		}
	})
}

// viewBehindDialog is a native view that the frame draws over the blurred workbench while a dialog is open.
type viewBehindDialog struct {
	view, key     uintptr
	box           layout.Rect
	width, height float32
}

// drawViewsBehindDialog draws the native views that the blurred workbench holds, each over its place.
func (s *Shell) drawViewsBehindDialog(c *ui.Context) {
	for _, behind := range s.surfaces.behindDialog {
		placedView(c, behind.view, behind.key, float32(behind.box.X), float32(behind.box.Y), behind.width, behind.height)
	}
	s.surfaces.behindDialog = s.surfaces.behindDialog[:0]
}

// pressSurface is a press on the card that holds a surface: the card of its tab or of its section, or the card of the window
// sidebar of its section. The press makes that card the scope of the text size and focuses it. A window sidebar takes no focus.
func (s *Shell) pressSurface(surface string) {
	if s.plane == nil {
		return
	}
	// A press on a shown layer below another shown layer raises it first, also a press on the overlay that holds the seat of the layer
	// (docs/spec/native-surfaces.md#surface-host-container).
	s.raiseLayer(s.tabOfSurface(surface))
	var sectionCard string
	if held := s.surfaces.held[surface]; held != nil && held.section != nil {
		sectionCard = held.section.Sidebar
		if held.section.Card != nil {
			sectionCard = *held.section.Card
		}
	}
	// A tab overlay stands in the card of the tab that it covers.
	tab := s.tabOfSurface(surface)
	for _, card := range s.contentCards() {
		if card.ID != sectionCard && !s.cardHoldsTab(card.ID, tab) {
			continue
		}
		s.pressPlace(CardScope(card.ID))
		if !isPlace(card.ID) && s.focused != card.ID {
			s.focusCard(card.ID)
		}
		return
	}
}

// cardHoldsTab reports whether the card holds the tab.
func (s *Shell) cardHoldsTab(card, tab string) bool {
	held, err := s.cardData(card)
	if err != nil || held == nil {
		return false
	}
	for _, item := range held.TabList() {
		if item.ID == tab {
			return true
		}
	}
	return false
}

// forgetUnseated forgets the section surfaces that no sidebar of the frame holds: a section lives while a drawn set holds it. A frame
// of the project home holds none, as the page empties its plane for the project home; a frame that drew neither the plane nor the project home tells
// nothing.
func (s *Shell) forgetUnseated() {
	if s.surfaces.drawnPlane == nil && !s.surfaces.drawnHome {
		return
	}
	var gone []string
	for _, id := range s.surfaces.order {
		if _, seated := s.surfaces.seated[id]; s.surfaces.held[id].section != nil && !seated {
			gone = append(gone, id)
		}
	}
	s.forgetSurfaces(gone)
}

// forgetSurfaces removes the surfaces of closed tabs: the next placement leaves them out, and the host closes their views.
func (s *Shell) forgetSurfaces(tabs []string) {
	for _, id := range tabs {
		if view := s.surfaces.views[id]; view != nil {
			if len(view.requests) > 0 {
				s.processes.loss(view.plugin).PeerLost += len(view.requests)
			}
			view.end()
		}
		s.processes.forgetView(id)
		s.unmountSpec(id)
		delete(s.surfaces.held, id)
		s.answerMounts(id, fmt.Errorf("surface %s closed before its view mounted", id))
		delete(s.surfaces.failed, id)
		delete(s.surfaces.reports, id)
		delete(s.surfaces.views, id)
		delete(s.surfaces.documents, id)
		delete(s.surfaces.detaching, id)
		delete(s.surfaces.detachFailed, id)
	}
	s.syncNotices()
	kept := s.surfaces.order[:0]
	for _, id := range s.surfaces.order {
		if s.surfaces.held[id] != nil {
			kept = append(kept, id)
		}
	}
	s.surfaces.order = kept
}

// surfaceDeclarations returns the declarations of the start values of unit: the core names of a surface document and the names
// of the plugin.
func (s *Shell) surfaceDeclarations(unit *installedUnit) (map[string]any, error) {
	marks := map[string]any{}
	for kind, own := range map[string][]json.RawMessage{"status": unit.Exposes.Status, "commands": unit.Exposes.Commands, "element": unit.Exposes.Element} {
		entries := []any{}
		for _, entry := range s.options.Declared.surface[kind] {
			entries = append(entries, entry)
		}
		for _, entry := range own {
			entries = append(entries, entry)
		}
		marks[kind] = entries
	}
	return marks, nil
}

// surfaceLine is what the placement of one surface depends on: its box of the frame, and the surface and the unit of its plugin,
// which are replaced and never changed. It compares with ==, so a value added here counts.
type surfaceLine struct {
	held    *heldSurface
	unit    *installedUnit
	visible bool
	dim     bool
	box     layout.Rect
	// layer and raise order the host of the surface among the hosts of the window, so a raise of a layer is a change of its line.
	layer int
	raise int
}

// surfaceLines moves each surface that the frame seats to its box, and returns the lines of the surfaces.
func (s *Shell) surfaceLines() []surfaceLine {
	lines := make([]surfaceLine, 0, len(s.surfaces.order))
	for _, id := range s.surfaces.order {
		held := s.surfaces.held[id]
		if !viewed(held) {
			continue
		}
		box, visible := s.surfaces.drawn[id]
		if visible {
			held.box = box
		}
		lines = append(lines, surfaceLine{held: held, unit: s.units[held.tab.Plugin], visible: visible, dim: visible && s.surfaceDimmed(id), box: held.box,
			layer: s.seatLayer(held), raise: s.layerRaise(s.tabOfSurface(id))})
	}
	return lines
}

// seatLayer is the layer of the seat of a held surface, which orders its surface host among the hosts of the window
// (docs/spec/native-surfaces.md#surface-host-container): dialogSeatLayer (30) for a dialog, layerSeatLayer (20) for the tab of a
// layer, whose record carries the mark of the layer, and for the overlay of such a tab, which takes the seat of the layer, and 10 for the surface of a card, a sidebar, another overlay
// or a service.
func (s *Shell) seatLayer(held *heldSurface) int {
	if held.dialog != nil {
		return dialogSeatLayer
	}
	if held.tab.IsLayer() || s.layerOf(s.tabOfSurface(held.tab.ID)) != nil {
		return layerSeatLayer
	}
	return 10
}

// viewed tells whether a view draws held: a spec surface has none, the window draws its tree, so no syncSurfaces holds it, shown or
// hidden (docs/spec/spec-renderer.md#seats-without-a-view).
func viewed(held *heldSurface) bool {
	_, spec := specUIOf(held)
	return !spec
}

// surfaceRequest returns the request of syncSurfaces for the surfaces that the host holds: a seated surface stands in its box
// and the others stay hidden.
func (s *Shell) surfaceRequest() (map[string]any, error) {
	surfaces := make([]map[string]any, 0, len(s.surfaces.order))
	table := []map[string]any{}
	tables := map[string]int{}
	for _, id := range s.surfaces.order {
		held := s.surfaces.held[id]
		if !viewed(held) {
			continue
		}
		unit := s.units[held.tab.Plugin]
		_, visible := s.surfaces.drawn[id]
		index, ok := tables[unit.ID]
		if !ok {
			marks, err := s.surfaceDeclarations(unit)
			if err != nil {
				return nil, err
			}
			index = len(table)
			tables[unit.ID] = index
			table = append(table, marks)
		}
		entry := map[string]any{"id": id, "layer": s.seatLayer(held), "raise": s.layerRaise(s.tabOfSurface(id)), "visible": visible, "dim": visible && s.surfaceDimmed(id), "plugin": unit.ID,
			"composition": held.composition, "x": held.box.X, "y": held.box.Y, "w": held.box.W, "h": held.box.H,
			"start": map[string]any{"params": tabMember(held.tab, "params", "null"), "origin": tabMember(held.tab, "origin", `{"directory":null}`),
				"project": held.project, "declarations": index, "diagnostics": rawOrNull(unit.Diagnostics), "section": held.section,
				"dialog": held.dialog,
				"icon":   held.startIcon(unit),
				// The setting viewProcess at the creation of the view decides whether it shares the process of its plugin
				// (docs/spec/plugin-processes.md#view-processes).
				"process": s.settings.Value("viewProcess")}}
		// The programs that the plugin of a view declares, which the host checks each run against (docs/spec/native-surfaces.md#program-runs).
		// The composition of the surface decides, because a section or a dialog of a plugin without a tab surface is a view too.
		var composition surfaceDeclaration
		if err := json.Unmarshal(held.composition, &composition); err != nil {
			return nil, fmt.Errorf("surface %s: composition: %w", id, err)
		}
		if composition.Kind == "view" && len(unit.Programs) > 0 {
			entry["programs"] = unit.Programs
		}
		surfaces = append(surfaces, entry)
	}
	// viewport is the size of the window that the frame laid out, which the host keeps with the layout transaction of the preparation
	// (docs/spec/native-surfaces.md#layout-transaction), as the page gives it.
	viewport := map[string]any{"width": s.drawnSize[0], "height": s.drawnSize[1]}
	return map[string]any{"settled": s.held == nil, "surfaces": surfaces, "titlebar": s.surfaces.row, "declarations": table,
		"viewport": viewport}, nil
}

// surfaceDimmed tells whether the setting dims the surface: a card has one surface shown, and the card without focus dims it.
func (s *Shell) surfaceDimmed(id string) bool {
	// A layer stands in no card, so no card focus dims it (docs/spec/plugins.md#layers).
	if s.layerOf(id) != nil {
		return false
	}
	return s.settings.Value("dim") == true && s.cardOfTab(s.tabOfSurface(id)) != s.focused
}

// tabMember returns the member name of the tab, or fallback for a tab without it, as a tab without parameters starts with null.
func tabMember(tab layout.Tab, name, fallback string) json.RawMessage {
	if value, ok := tab.Rest[name]; ok {
		return value
	}
	return json.RawMessage(fallback)
}

func rawOrNull(value json.RawMessage) json.RawMessage {
	if len(value) == 0 {
		return json.RawMessage("null")
	}
	return value
}

// placementSource is the source of the error of a placement that failed, which the presentation of every surface after a later
// placement withdraws.
const placementSource = "placement"

// withdrawWhenPresented withdraws the error of a failed placement once every surface has presented. The failure names a surface that
// did not present, which the placement of another change does not end. A placement that fails during the wait keeps its failure, and
// the placement after it asks again. A wait that ends without the presentation asks nothing again: the next placement that succeeds
// asks again. The record of the failure stays in the log.
func (s *Shell) withdrawWhenPresented() {
	if s.surfaces.withdrawing || s.surfaces.closed || !s.errors.ShownFrom(workbenchErrorPlace, placementSource) {
		return
	}
	s.surfaces.withdrawing = true
	s.calls.Call("waitPresented", nil, func(_ any, err error) {
		s.surfaces.withdrawing = false
		if s.surfaces.failure != nil || err != nil {
			return
		}
		if s.errors.HideFrom(workbenchErrorPlace, placementSource) {
			s.options.Invalidate()
		}
	})
}

// placeSurfaces places the surfaces when the frame moved one of them. One placement runs at a time, and the frame that
// follows it places what changed meanwhile.
func (s *Shell) placeSurfaces() {
	lines := s.surfaceLines()
	// The first row is part of the placement: the host sets the title bar, and so the window buttons, with the frame that draws the row
	// (frameLayout of packages/workbench/frame-text.js), also when no surface moved.
	same := slices.Equal(lines, s.surfaces.placed) && (s.surfaces.titlebar == 0 || s.surfaces.row == s.surfaces.titlebar)
	if !same && s.surfaces.opened == 0 && s.surfaces.cancelling > 0 {
		// The cancel of a layout that an earlier frame opened is a host call, and until the host ends that layout it holds the frames
		// of the window and opens no other one. The frame places nothing, and the answer of the cancel asks for the frame that places
		// these lines; a running placement learns that the window drew other lines.
		s.surfaces.moved = s.surfaces.moved || s.surfaces.running
		s.surfaces.afterCancel = true
		return
	}
	if !same {
		s.openLayout()
	}
	if s.surfaces.running {
		// The answer of the running placement decides about the opened layout (placeOpened).
		s.surfaces.moved = s.surfaces.moved || !same
		return
	}
	// The opened layout holds the frames of the window, so no later frame ends it: the placement that this call decides hands it to
	// its preparation, and a call that makes no preparation cancels it here, whichever way it returns.
	defer s.cancelOpened()
	// The host ends a run on a settled placement, so the end of a run places also when its last move placed these lines.
	runEnds := s.surfaces.going && s.held == nil
	if same && !runEnds {
		s.afterKeyboard(s.surfaces.commits)
		s.surfaces.commits = nil
		return
	}
	if s.surfaces.layoutFault {
		// The placement fails without a change, so the next frame places the lines again, also when the window came back to
		// the lines of the last placement.
		s.surfaces.layoutFault = false
		s.surfaces.placing, s.surfaces.commits = s.surfaces.commits, nil
		s.surfaces.placed = nil
		s.placed(errors.New(layoutFaultText))
		s.options.Invalidate()
		return
	}
	// The host removes each surface that the request leaves out, and the keyboard calls go in an order of their own, which no
	// placement waits for. While the host has not answered a keyboard call to a surface that these lines leave out, the frame places
	// nothing, as while a placement runs, and the frame after the answer places them; the host would refuse the call after the
	// removal (docs/spec/native-surfaces.md#keyboard-of-a-surface).
	if s.keyboardSentToAnyBut(s.surfaces.order) {
		s.calls.AfterOrder(keyboardOrder, s.options.Invalidate)
		return
	}
	request, err := s.surfaceRequest()
	if err != nil {
		s.fail(err)
		return
	}
	// The preparation of these lines takes the opened layout over, and the host cancels it when the preparation fails.
	handed := s.surfaces.opened
	s.surfaces.opened = 0
	s.surfaces.placed, s.surfaces.titlebar = lines, s.surfaces.row
	s.surfaces.running = true
	settledNow, _ := request["settled"].(bool) // silent: surfaceRequest writes settled as a bool.
	s.followRun(!settledNow)
	record := s.surfaceRecord(lines, settledNow)
	s.surfaces.latest = record
	s.surfaces.placedAt = s.options.Now()
	s.surfaces.placing, s.surfaces.commits = s.surfaces.commits, nil
	for _, id := range s.surfaces.order {
		held := s.surfaces.held[id]
		if held.declared {
			continue
		}
		held.declared = true
		unit := s.units[held.tab.Plugin]
		s.calls.CallInOrder(surfaceOrder, "compositionDeclare", map[string]any{"surface": id, "plugin": unit.ID, "composition": held.composition},
			func(_ any, err error) {
				if err != nil {
					s.fail(fmt.Errorf("surface %s: %w", id, err))
				}
			})
	}
	settled := request["settled"]
	requested := slices.Clone(s.surfaces.order)
	prepare := func() { s.prepareSurfaces(request, settled, requested, record) }
	// A placement with a view waits for the answer of the latest setTheme. After a refused theme it sends that theme again, and a
	// refusal of the theme that it waits for refuses it with the name of the call; a placement without a view goes on
	// (docs/spec/native-surfaces.md#view-surfaces).
	if !s.placesView() || (s.theme.pending == 0 && s.theme.refused == nil) {
		prepare()
		return
	}
	if s.theme.pending == 0 {
		s.sendTheme(s.theme.values)
	}
	s.calls.AfterOrder(surfaceOrder, func() {
		if s.theme.refused == nil {
			prepare()
			return
		}
		if handed != 0 {
			s.calls.CallInOrder(surfaceOrder, "cancelSurfaces", map[string]any{"ticket": handed}, func(_ any, err error) {
				if err != nil {
					s.fail(fmt.Errorf("cancelling the layout of the frame: %w", err))
				}
			})
		}
		s.placed(fmt.Errorf("setTheme: %w", s.theme.refused))
		s.placeOpened()
	})
}

// placesView tells whether the surfaces of the placement hold a view.
func (s *Shell) placesView() bool {
	for _, id := range s.surfaces.order {
		held := s.surfaces.held[id]
		if held == nil {
			continue
		}
		var composition struct {
			Kind string `json:"kind"`
		}
		if json.Unmarshal(held.composition, &composition) == nil && composition.Kind == "view" {
			return true
		}
	}
	return false
}

// prepareSurfaces sends the preparation of a placement, request, and then its presentation with settled; requested are the surfaces of
// the request and record the record of the placement.
func (s *Shell) prepareSurfaces(request map[string]any, settled any, requested []string, record *VerifyRecord) {
	s.calls.CallInOrder(surfaceOrder, "syncSurfaces", request, func(value any, err error) {
		if err != nil {
			s.placed(err)
			s.placeOpened()
			return
		}
		prepared, err := decode[struct {
			Ticket     json.RawMessage `json:"ticket"`
			Placements json.RawMessage `json:"placements"`
			Chrome     json.RawMessage `json:"chrome"`
		}](value)
		if err == nil {
			err = s.followChrome(prepared.Chrome)
		}
		if err != nil {
			s.placed(err)
			s.placeOpened()
			return
		}
		s.calls.CallInOrder(surfaceOrder, "presentSurfaces", map[string]any{"ticket": prepared.Ticket, "placements": prepared.Placements, "settled": settled},
			func(answer any, err error) {
				moved := s.surfaces.moved
				s.surfaces.moved = false
				if moved {
					s.surfaces.placed = nil
				}
				if err == nil {
					err = s.seatRecord(record, answer, !moved)
				}
				if err == nil {
					for _, id := range requested {
						if held := s.surfaces.held[id]; held != nil {
							held.hosted = true
							s.answerMounts(id, nil)
						}
					}
				}
				s.placed(err)
				// The plane keeps what it drew once its settled placement presented and no later placement replaced it, as the page
				// keeps after a settled render (packages/workbench/index.html onRender): the choices of a drawn sidebar reach the store
				// there and not at the next flush.
				if err == nil && record.Settled && s.surfaces.latest == record {
					s.keep()
				}
				s.placeOpened()
				s.options.Invalidate()
			})
	})
}

// openLayout opens the layout transaction of the window in the frame that draws other lines than the last placement, before the
// frame presents: the elements of the frame set the frames of the surface hosts in the Core Animation transaction of the frame, which
// would otherwise show the new geometry before the image regions present the raster of the new size
// (docs/spec/native-surfaces.md#regions). The preparation of those lines takes the transaction over (docs/spec/hosts.md#native-views).
// The host opens none while a layout transaction holds the frames of the window, whose frame of the transaction draws inside it.
func (s *Shell) openLayout() {
	if s.surfaces.opened != 0 {
		return
	}
	ticket, err := s.options.OpenLayout()
	if err != nil {
		s.fail(fmt.Errorf("opening the layout of the frame: %w", err))
		return
	}
	s.surfaces.opened = ticket
}

// cancelOpened cancels the opened layout for a placement that ends without a preparation, which commits it and releases the frames
// of the window; a layout that a preparation took over is no longer the open one, and its cancel changes nothing.
func (s *Shell) cancelOpened() {
	ticket := s.surfaces.opened
	s.surfaces.opened = 0
	if ticket == 0 {
		return
	}
	s.surfaces.cancelling++
	s.calls.CallInOrder(surfaceOrder, "cancelSurfaces", map[string]any{"ticket": ticket}, func(_ any, err error) {
		s.surfaces.cancelling--
		if err != nil {
			s.fail(fmt.Errorf("cancelling the layout of the frame: %w", err))
		}
		if s.surfaces.cancelling == 0 && s.surfaces.afterCancel {
			s.surfaces.afterCancel = false
			s.options.Invalidate()
		}
	})
}

// followRun tells each view the start of a run: an update that continues, such as a divider drag. The view asks for one frame, so
// the first size of the run waits for the display like every later size (docs/spec/native-surfaces.md#view-surfaces).
func (s *Shell) followRun(going bool) {
	if going == s.surfaces.going {
		return
	}
	s.surfaces.going = going
	if !going {
		return
	}
	for surface, view := range s.surfaces.views {
		s.pushView(surface, view, "run-start", map[string]any{})
	}
}

// placed ends a placement. A failure shows as the layout queue of the main page shows it, `surface presentation failed: <text>`,
// which is the one record of that failure (docs/spec/hosts.md#application-log).
func (s *Shell) placed(err error) {
	s.surfaces.running = false
	var failure *string
	if err != nil {
		s.errors.ShowFrom(workbenchErrorPlace, placementSource, "surface presentation failed: "+err.Error(), "")
		s.options.Invalidate()
		text := err.Error()
		failure = &text
	}
	s.surfaces.failure = failure
	if err == nil {
		s.withdrawWhenPresented()
	}
	s.verifyLater()
	placing := s.surfaces.placing
	s.surfaces.placing = nil
	if err != nil {
		s.answerCommits(placing, err)
		return
	}
	s.afterKeyboard(placing)
	s.followKeyboard(false)
	s.endRestores()
}

// placeOpened places the lines of a frame that drew them while a placement ran and opened the layout: the layout holds the frames
// of the window, so no frame comes to place them, and they are placed from the frame that drew them.
func (s *Shell) placeOpened() {
	if s.surfaces.opened != 0 {
		s.placeSurfaces()
	}
}

// endRestores ends the restore of each restoring tab whose surface the host placed.
func (s *Shell) endRestores() {
	if s.tabs == nil {
		return
	}
	for _, id := range s.surfaces.order {
		if s.tabs.saver.State(id) != "restoring" {
			continue
		}
		s.storedSessionOf(id, func(session *storedSession) {
			if s.tabs.saver.State(id) == "restoring" {
				if err := s.tabs.saver.Restored(id, session.history); err != nil {
					s.fail(err)
				}
			}
		})
	}
}

func (s *Shell) answerCommits(commits []func(err error), err error) {
	for _, answer := range commits {
		answer(err)
	}
}

// commitSurfaces leaves the surfaces of the unloaded tabs out of the next placement, and answers after the host replied to it. A frame
// runs the placement.
func (s *Shell) commitSurfaces(answer func(err error)) {
	unloaded := s.tabs.saver.Place(s.surfaces.order).Unload
	s.forgetSurfaces(unloaded)
	// An unloaded tab keeps its label, which the report of its view held.
	for _, tab := range unloaded {
		if label := s.tabs.states.Label(tab); label != nil {
			s.report(tab).Title = *label
		}
	}
	s.afterPlacement(answer)
}

// afterPlacement answers after the host replied to the next placement and to the keyboard call that follows it. A frame runs
// the placement.
func (s *Shell) afterPlacement(answer func(err error)) {
	s.surfaces.commits = append(s.surfaces.commits, answer)
	s.options.Invalidate()
}

// registerPlacementLast answers workbench.placement.last, which the host asks before it waits for the presentation of the window
// (docs/spec/host-contract.md, exposure.window-presented.waits-for-the-last-placement). It answers after the host replied to the
// placement that holds every change made before the request. A placement that runs meanwhile holds none of the later changes, so
// it does not count, and a window with nothing to place answers at its next frame. It answers the failure of that placement.
func (s *Shell) registerPlacementLast() {
	s.registry.Method("workbench.placement.last", func(_ json.RawMessage, answer func(any, error)) {
		s.afterPlacement(func(err error) { answer(nil, err) })
	})
}
