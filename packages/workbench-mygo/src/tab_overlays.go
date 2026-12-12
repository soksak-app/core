package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The tab overlays of the loaded plugins (docs/spec/plugins.md#tab-overlays): a view of a plugin that covers the content of a tab of
// another plugin, the surface kind overlay with the id overlay/<tab id>/<plugin>.<id>. The first show of an overlay on a tab opens it,
// and it stays until the tab closes or the workbench starts again; while it is shown and its tab is the shown tab of a drawn card, it
// holds the seat of the tab, which keeps its surface hidden at the frame of its last placement.

// overlayPrefix starts the id of every tab overlay surface. No space has the id overlay, so no section surface has the prefix.
const overlayPrefix = "overlay/"

// overlaySurface tells whether a surface id names a tab overlay.
func overlaySurface(surface string) bool { return strings.HasPrefix(surface, overlayPrefix) }

// overlaySurfaceID is the surface id of the overlay name over the tab id.
func overlaySurfaceID(tab, name string) string { return overlayPrefix + tab + "/" + name }

// overlayRefusal is the refusal of a view call that presents a tab, made by a tab overlay, and nil for any other call.
func overlayRefusal(command string) error {
	if strings.HasPrefix(command, "tab.") || presentingCalls[command] {
		return fmt.Errorf("view call %s is not served to a tab overlay", command)
	}
	return nil
}

// TabOverlay is an overlay that a plugin draws over the tabs of the plugins of a category, as tabOverlays of plugin.json declares it. The
// readers of the manifest have checked its form.
type TabOverlay struct {
	ID    string `json:"id"`
	Label string `json:"label"`
	On    struct {
		Category string `json:"category"`
		// Apps are the program names whose tabs the overlay matches, and nil for every tab of the category.
		Apps []string `json:"apps"`
	} `json:"on"`
	// State is the declaration {format, maxBytes} of the overlay state, and nil for an overlay that keeps none
	// (docs/spec/plugins.md#overlay-state).
	State *surfaceUnload `json:"state"`
	// Composition is the view composition of the overlay, as plugin.json holds it.
	Composition json.RawMessage `json:"composition"`
}

// overlayStart names the tab that an overlay surface covers and the overlay, the member that makes a held surface a tab overlay.
type overlayStart struct {
	Tab     string
	Overlay string
}

// tabOverlayStatus is an overlay of a tab as core.grid reports it and as the head of its card draws it.
type tabOverlayStatus struct {
	Overlay string `json:"overlay"`
	Label   string `json:"label"`
	Shown   bool   `json:"shown"`
}

// tabOverlayParam is the params of core.tab.overlay and of a toggle. Shown is a pointer, so a request without it is refused.
type tabOverlayParam struct {
	Tab     string `json:"tab"`
	Overlay string `json:"overlay"`
	Shown   *bool  `json:"shown"`
}

// declaredOverlay is the declaration of the overlay name of a loaded plugin, and nil when no loaded plugin declares it.
func (s *Shell) declaredOverlay(name string) (*LoadedPlugin, *TabOverlay) {
	for i := range s.plugins {
		plugin := &s.plugins[i]
		for j := range plugin.TabOverlays {
			if plugin.ID+"."+plugin.TabOverlays[j].ID == name {
				return plugin, &plugin.TabOverlays[j]
			}
		}
	}
	return nil, nil
}

// storedOverlay is the member overlay that the tab stores, and "" for a tab that shows its own content.
func storedOverlay(tab layout.Tab) string {
	var name string
	// silent: the stored layout check refuses a member overlay that is not an overlay name, so a member that reads is a text.
	if raw, ok := tab.Rest["overlay"]; ok && json.Unmarshal(raw, &name) != nil {
		return ""
	}
	return name
}

// storedOverlays are the overlays that matched the tab and that it stores in its member overlays, which stay overlays of the tab
// (docs/spec/plugins.md#tab-overlays).
func storedOverlays(tab layout.Tab) []string {
	var names []string
	// silent: the stored layout check refuses a member overlays that is not a list of overlay names, so a member that reads is one.
	if raw, ok := tab.Rest["overlays"]; ok && json.Unmarshal(raw, &names) != nil {
		return nil
	}
	return names
}

// storedOverlaySurfaces are the retain entries of the overlays that the tab stores: the surface overlay/<tab>/<overlay> of each overlay
// in its member overlays and then overlay, once, with root and the plugin whose id the overlay name holds before its last dot.
func storedOverlaySurfaces(tab layout.Tab, root string) []retainedSurface {
	names := storedOverlays(tab)
	if shown := storedOverlay(tab); shown != "" {
		names = append(names, shown)
	}
	seen := map[string]bool{}
	surfaces := []retainedSurface{}
	for _, name := range names {
		if seen[name] {
			continue
		}
		seen[name] = true
		surfaces = append(surfaces, retainedSurface{overlaySurfaceID(tab.ID, name), root, name[:strings.LastIndex(name, ".")]})
	}
	return surfaces
}

// withOverlay returns tab with its member overlay name when shown, and without the member overlay otherwise, in a new map of members, so
// a stored copy of the tab keeps its own members.
func withOverlay(tab layout.Tab, name string, shown bool) (layout.Tab, error) {
	rest := maps.Clone(tab.Rest)
	if rest == nil {
		rest = map[string]json.RawMessage{}
	}
	if shown {
		text, err := json.Marshal(name)
		if err != nil {
			return layout.Tab{}, err
		}
		rest["overlay"] = text
	} else {
		delete(rest, "overlay")
	}
	tab.Rest = rest
	return tab, nil
}

// storeOfferedOverlays stores in each tab of the shown layout, the tabs of the layers without a home included, the overlays that it is
// offered and does not store yet, after the program state of a tab changed: an overlay that matched a tab stays an overlay of it while the
// tab exists (docs/spec/plugins.md#tab-overlays).
func (s *Shell) storeOfferedOverlays() error {
	if s.plane == nil {
		return nil
	}
	changed := false
	for _, card := range s.contentCards() {
		data, err := s.cardData(card.ID)
		if err != nil || data == nil {
			continue
		}
		stored := false
		for index, tab := range data.Tabs {
			offered, added, err := s.withOffered(tab)
			if err != nil {
				return err
			}
			if added {
				data.Tabs[index] = offered
				stored = true
			}
		}
		if stored {
			if err := s.storeCard(card.ID, data); err != nil {
				return err
			}
			changed = true
		}
	}
	// The tabs of the layers without a home are tabs of the shown space too (docs/spec/plugins.md#layers).
	loose := slices.Clone(s.looseLayers)
	for index, tab := range loose {
		offered, added, err := s.withOffered(tab)
		if err != nil {
			return err
		}
		if added {
			loose[index] = offered
			s.looseLayers = loose
			changed = true
		}
	}
	if changed {
		s.settle()
	}
	return nil
}

// withOffered returns tab with the overlays that it is offered and does not store yet added to its member overlays, in a new map of
// members, and whether it added one. A tab of a plugin that the window did not load is offered none.
func (s *Shell) withOffered(tab layout.Tab) (layout.Tab, bool, error) {
	if s.loadedPlugin(tab.Plugin) == nil {
		return tab, false, nil
	}
	names := storedOverlays(tab)
	added := false
	for _, overlay := range s.tabOverlays(tab) {
		if !slices.Contains(names, overlay.Overlay) {
			names = append(names, overlay.Overlay)
			added = true
		}
	}
	if !added {
		return tab, false, nil
	}
	text, err := json.Marshal(names)
	if err != nil {
		return layout.Tab{}, false, err
	}
	rest := maps.Clone(tab.Rest)
	if rest == nil {
		rest = map[string]json.RawMessage{}
	}
	rest["overlays"] = text
	tab.Rest = rest
	return tab, true, nil
}

// activityChanged stores the overlays that a changed program state offers and draws the window again.
func (s *Shell) activityChanged() {
	if err := s.storeOfferedOverlays(); err != nil {
		s.fail(err)
	}
	s.options.Invalidate()
}

// shownOverlay is the shown overlay of the tab: the name that it stores when a loaded plugin declares it, and "" otherwise.
func (s *Shell) shownOverlay(tab layout.Tab) string {
	name := storedOverlay(tab)
	if name == "" {
		return ""
	}
	if _, overlay := s.declaredOverlay(name); overlay == nil {
		return ""
	}
	return name
}

// seatedID is the surface that the seat of the shown tab holds: its shown overlay, or the tab itself.
func (s *Shell) seatedID(tab layout.Tab) string {
	if name := s.shownOverlay(tab); name != "" {
		return overlaySurfaceID(tab.ID, name)
	}
	return tab.ID
}

// tabOfSurface is the tab that a surface stands for: the covered tab of a tab overlay, and the surface itself for any other.
func (s *Shell) tabOfSurface(surface string) string {
	if held := s.surfaces.held[surface]; held != nil && held.overlay != nil {
		return held.overlay.Tab
	}
	return surface
}

// tabOverlays returns the overlays of tab: the overlays of the loaded plugins whose category the plugin of the tab lists and whose apps,
// when declared, hold the app of the program state of the tab, the overlays open on the tab and its stored shown overlay, in the order of
// the plugin ids and of each list. A tab without one has an empty list, so core.grid reports [].
func (s *Shell) tabOverlays(tab layout.Tab) []tabOverlayStatus {
	overlays := []tabOverlayStatus{}
	owner := s.loadedPlugin(tab.Plugin)
	stored := storedOverlay(tab)
	matched := storedOverlays(tab)
	open := s.overlaysOpen[tab.ID]
	// s.plugins is sorted by id (readLoadedPlugins), so the overlays follow the order of the plugin ids.
	for _, plugin := range s.plugins {
		for _, overlay := range plugin.TabOverlays {
			name := plugin.ID + "." + overlay.ID
			if slices.Contains(open, name) || slices.Contains(matched, name) || name == stored || (owner != nil && s.tabOverlayMatches(overlay, owner, tab.ID)) {
				overlays = append(overlays, tabOverlayStatus{Overlay: name, Label: overlay.Label, Shown: name == stored})
			}
		}
	}
	return overlays
}

// tabOverlayMatches tells whether overlay matches the tab id of the plugin owner: owner lists the category of the overlay, and the
// program state of the tab has an app that the overlay lists, unless it lists none.
func (s *Shell) tabOverlayMatches(overlay TabOverlay, owner *LoadedPlugin, id string) bool {
	if !slices.Contains(owner.Categories, overlay.On.Category) {
		return false
	}
	if overlay.On.Apps == nil {
		return true
	}
	program := s.tabProgram(id)
	return program != nil && program.App != nil && slices.Contains(overlay.On.Apps, *program.App)
}

// openOverlay keeps the overlay name open on the tab id.
func (s *Shell) openOverlay(tab, name string) {
	if !slices.Contains(s.overlaysOpen[tab], name) {
		s.overlaysOpen[tab] = append(s.overlaysOpen[tab], name)
	}
}

// overlayHeld is the held surface of the overlay name over tab: its composition, the params {tab} and the origin of the tab, and no
// section and no dialog.
func (s *Shell) overlayHeld(tab layout.Tab, name string, box layout.Rect) (*heldSurface, error) {
	plugin, overlay := s.declaredOverlay(name)
	params, err := json.Marshal(map[string]string{"tab": tab.ID})
	if err != nil {
		return nil, err
	}
	rest := map[string]json.RawMessage{"params": params}
	if origin, ok := tab.Rest["origin"]; ok {
		rest["origin"] = origin
	}
	return &heldSurface{tab: layout.Tab{ID: overlaySurfaceID(tab.ID, name), Plugin: plugin.ID, Rest: rest}, composition: overlay.Composition,
		box: box, overlay: &overlayStart{Tab: tab.ID, Overlay: name}}, nil
}

// standOverlay seats the shown overlay name of the shown tab at box, and holds the surface of the tab hidden at the same box, so the tab
// keeps running at the size of its seat (docs/spec/plugins.md#tab-overlays).
func (s *Shell) standOverlay(c *ui.Context, tab layout.Tab, name string, unit *installedUnit, box layout.Rect) {
	s.openOverlay(tab.ID, name)
	held, err := s.overlayHeld(tab, name, box)
	if err != nil {
		s.fail(err)
		return
	}
	if _, stopped := s.surfaces.stopped(held.tab.ID); stopped {
		s.surfaceStateText(c, "열 수 없음")
		return
	}
	s.holdSurface(&heldSurface{tab: tab, composition: unit.Composition, box: box})
	s.standSurface(c, held, box)
}

// overlaysOf are the held tab overlays of the tabs ids.
func (s *Shell) overlaysOf(tabs []string) []string {
	var out []string
	for _, id := range s.surfaces.order {
		if held := s.surfaces.held[id]; held.overlay != nil && slices.Contains(tabs, held.overlay.Tab) {
			out = append(out, id)
		}
	}
	return out
}

// registerTabOverlays registers core.tab.overlay, which shows an overlay over its tab or hides it (docs/spec/plugins.md#tab-overlays).
func (s *Shell) registerTabOverlays() {
	command(s, "core.tab.overlay", func(value tabOverlayParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.showTabOverlay(value)
	})
}

// showTabOverlay shows or hides the overlay of value over its tab, named as core.layout.select names it, the tab of a layer without a home
// included: the tab stores its shown overlay as its member overlay, and the active tab of the card and the focused card stay. An overlay
// that is not an overlay of the tab is refused with the resolved id of the tab.
func (s *Shell) showTabOverlay(value tabOverlayParam) (map[string]any, error) {
	if value.Shown == nil {
		return nil, fmt.Errorf("shown must be a boolean")
	}
	// The tab of a layer without a home is a tab of the shown space that no card holds (docs/spec/plugins.md#layers).
	card, id := "", value.Tab
	if s.looseIndex(value.Tab) < 0 {
		var err error
		if card, id, err = s.layoutTab(value.Tab); err != nil {
			return nil, err
		}
	}
	tab, err := s.tabOf(id)
	if err != nil {
		return nil, err
	}
	if !slices.ContainsFunc(s.tabOverlays(tab), func(entry tabOverlayStatus) bool { return entry.Overlay == value.Overlay }) {
		return nil, fmt.Errorf("tab overlay %s does not match tab %s", value.Overlay, id)
	}
	answer := map[string]any{"tab": id, "overlay": value.Overlay, "shown": *value.Shown, "surface": overlaySurfaceID(id, value.Overlay)}
	if *value.Shown {
		s.openOverlay(id, value.Overlay)
	}
	stored := storedOverlay(tab)
	if (*value.Shown && stored == value.Overlay) || (!*value.Shown && stored != value.Overlay) {
		s.options.Invalidate()
		return answer, nil
	}
	if card == "" {
		loose := slices.Clone(s.looseLayers)
		index := s.looseIndex(id)
		if loose[index], err = withOverlay(loose[index], value.Overlay, *value.Shown); err != nil {
			return nil, err
		}
		s.looseLayers = loose
		s.settle()
		return answer, nil
	}
	data, err := s.cardData(card)
	if err != nil {
		return nil, err
	}
	index := slices.IndexFunc(data.Tabs, func(item layout.Tab) bool { return item.ID == id })
	if *value.Shown {
		name, err := json.Marshal(value.Overlay)
		if err != nil {
			return nil, err
		}
		if data.Tabs[index].Rest == nil {
			data.Tabs[index].Rest = map[string]json.RawMessage{}
		}
		data.Tabs[index].Rest["overlay"] = name
	} else {
		delete(data.Tabs[index].Rest, "overlay")
	}
	if err := s.storeCard(card, data); err != nil {
		return nil, err
	}
	s.settle()
	return answer, nil
}

// overlayTogglesWidth is the width that the toggles of overlays take in a head, each label at the small text size with the padding and the
// border of the button, and the gap between them; 0 without one.
func (s *Shell) overlayTogglesWidth(c *ui.Context, overlays []tabOverlayStatus) float32 {
	if len(overlays) == 0 {
		return 0
	}
	width := float32(len(overlays)-1) * s.metrics.cardActsGap
	for _, overlay := range overlays {
		width += s.overlayToggleWidth(c, overlay)
	}
	return width
}

// overlayToggleWidth is the width of the toggle of overlay: its label, the padding u-4 and the border on each side.
func (s *Shell) overlayToggleWidth(c *ui.Context, overlay tabOverlayStatus) float32 {
	return textWidth(c, overlay.Label, s.textSmall(), s.fontFamily()) + 2*s.metrics.space2 + 2*s.palette.BorderWidth
}

// drawOverlayToggles draws the toggles of overlays of the shown tab in the head of its card, each running core.tab.overlay with its tab, its
// overlay and the opposite of its shown state.
// drawAbsentOverlayToggles keeps the toggles of the overlays of tab out of the flow while the head folds them into ⋯, so each stays an
// element of the head that the ⋯ menu lists (docs/spec/plugins.md#tab-overlays).
func (s *Shell) drawAbsentOverlayToggles(c *ui.Context, tab layout.Tab, overlays []tabOverlayStatus) {
	for _, overlay := range overlays {
		shown := !overlay.Shown
		s.binder.Absent(c, "core.tab.overlay", "core.tab.overlay", tab.ID+"/"+overlay.Overlay,
			tabOverlayParam{Tab: tab.ID, Overlay: overlay.Overlay, Shown: &shown})
	}
}

func (s *Shell) drawOverlayToggles(c *ui.Context, tab layout.Tab, overlays []tabOverlayStatus) {
	if len(overlays) == 0 {
		return
	}
	// The row of the toggles is cardOverlayRow of the spec.
	s.cardOverlayRow(c, func() {
		for _, overlay := range overlays {
			shown := !overlay.Shown
			// The toggle is controlsOverlayToggle of docs/spec/components/controls.json, whose title the ⋯ menu also shows.
			s.controlsOverlayToggle(c, "core.tab.overlay", "core.tab.overlay", overlay.Label, tab.ID+"/"+overlay.Overlay,
				tabOverlayParam{Tab: tab.ID, Overlay: overlay.Overlay, Shown: &shown}, overlay.Shown)
		}
	})
}
