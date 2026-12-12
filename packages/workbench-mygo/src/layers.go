package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"reflect"
	"slices"
	"strings"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The layers of a window (docs/spec/plugins.md#layers): core.layer.place turns a tab of a content card of the shown space, whose plugin
// declares the presentation layer, into a layer, the tab surface itself in a floating frame over the cards. One model holds it: the tab
// stays in the data of its home card at its place with the mark layer {frame, shown}, which the stored layout and core.grid carry. The
// card neither selects nor draws the tab; the surface keeps its id, its view and its session. A layer without a home, whose card closed or
// that core.layout.open opened, is a tab of the list of the space, which no card holds, so no tab is in two places.

// layerEntry is one layer of the shown space as its home card or the list of the layers without a home holds it: the tab record, its frame
// in points of the content of the window, whether it is shown, and the card that holds it, "" for a layer without a home.
type layerEntry struct {
	tab   layout.Tab
	frame layerFrame
	shown bool
	home  string
}

// layerFrame is the frame of a layer, in points of the content of the window from its top-left corner.
type layerFrame = layout.LayerFrame

// defaultLayerFrame is the frame of a layer placed without one, and layerLeast the least size of a frame.
var defaultLayerFrame = layerFrame{X: 80, Y: 80, Width: 640, Height: 420}

const (
	layerLeastWidth  = 200
	layerLeastHeight = 120
)

// layerFrameRefusal is the refusal of a frame with a coordinate that is no finite number or a size below the least size.
const layerFrameRefusal = "frame needs finite x and y and a size of at least 200 by 120"

// layerFrameParam is the frame of core.layer.place as the request gives it; a member that the request leaves out is nil.
type layerFrameParam struct {
	X      *float64 `json:"x"`
	Y      *float64 `json:"y"`
	Width  *float64 `json:"width"`
	Height *float64 `json:"height"`
}

type layerPlaceParam struct {
	Tab string `json:"tab"`
	// Home is the content card that the tab joins as its last tab and that becomes the home of the layer; without it the home is the card
	// of the tab.
	Home  *string          `json:"home"`
	Frame *layerFrameParam `json:"frame"`
	// Shown is false for a layer made closed; a place without it makes a shown layer and leaves a layer as it is.
	Shown *bool `json:"shown"`
}

// layerStatusEntry is an entry of the status core.layers.
type layerStatusEntry struct {
	Tab      string     `json:"tab"`
	Plugin   string     `json:"plugin"`
	Title    *string    `json:"title"`
	Frame    layerFrame `json:"frame"`
	Shown    bool       `json:"shown"`
	Home     *string    `json:"home"`
	Activity *string    `json:"activity"`
	// Note is the note of the tab, which no workbench follows before F1983-5, so it is null (docs/spec/activity.md).
	Note *string `json:"note"`
}

// checkLayerFrame reads the frame of a place, which needs finite numbers and the least size.
func checkLayerFrame(value *layerFrameParam) (layerFrame, error) {
	for _, member := range []*float64{value.X, value.Y, value.Width, value.Height} {
		if member == nil || math.IsNaN(*member) || math.IsInf(*member, 0) {
			return layerFrame{}, fmt.Errorf("%s", layerFrameRefusal)
		}
	}
	if *value.Width < layerLeastWidth || *value.Height < layerLeastHeight {
		return layerFrame{}, fmt.Errorf("%s", layerFrameRefusal)
	}
	return layerFrame{X: *value.X, Y: *value.Y, Width: *value.Width, Height: *value.Height}, nil
}

// spaceKey is the key of the space of a project among the spaces that the window adopted.
func spaceKey(project, space string) string { return project + "\x00" + space }

// shownLayers are the layers of the shown space in the order of core.grid, the order of the content cards and of their tabs.
func (s *Shell) shownLayers() []*layerEntry {
	if s.plane == nil || s.opened() == nil {
		return nil
	}
	var layers []*layerEntry
	for _, card := range s.contentCards() {
		data, err := layout.DecodeCardData(card.Data)
		if err != nil || data == nil {
			continue // A place card has no tabs, and the shell refuses a stored card that does not read when it loads the space.
		}
		for _, tab := range data.TabList() {
			if mark := tab.Layer(); mark != nil {
				layers = append(layers, &layerEntry{tab: tab, frame: mark.Frame, shown: mark.Shown, home: card.ID})
			}
		}
	}
	// The layers without a home follow the layers of the cards, in the order of their list.
	for _, tab := range s.looseLayers {
		if mark := tab.Layer(); mark != nil {
			layers = append(layers, &layerEntry{tab: tab, frame: mark.Frame, shown: mark.Shown})
		}
	}
	return layers
}

// looseIndex returns the index of the tab id in the list of the layers without a home of the shown space, or -1.
func (s *Shell) looseIndex(id string) int {
	return slices.IndexFunc(s.looseLayers, func(tab layout.Tab) bool { return tab.ID == id })
}

// leaveLayerPlace takes the tab of the layer entry out of its place: its home card, which selects the tab that a close would select and
// stays, or the list of the layers without a home.
func (s *Shell) leaveLayerPlace(entry *layerEntry) error {
	if entry.home == "" {
		if index := s.looseIndex(entry.tab.ID); index >= 0 {
			s.looseLayers = slices.Delete(slices.Clone(s.looseLayers), index, index+1)
		}
		return nil
	}
	home, err := s.cardData(entry.home)
	if err != nil {
		return err
	}
	home.RemoveTab(entry.tab.ID)
	home.SettleActiveTab()
	return s.storeCard(entry.home, home)
}

// keepLayersOf takes the layer tabs of the content cards ids out of their cards into the end of the list of the layers without a home, in
// the order of the cards and of their tabs, before the cards close: each stays a layer at its frame, shown or closed
// (docs/spec/plugins.md#layers).
func (s *Shell) keepLayersOf(ids []string) {
	for _, id := range ids {
		data, err := s.cardData(id)
		if err != nil || data == nil {
			continue // A place card holds no tab.
		}
		for _, tab := range data.TabList() {
			if tab.IsLayer() {
				s.looseLayers = append(slices.Clone(s.looseLayers), tab)
			}
		}
	}
}

// showLooseLayer serves the select of the tab of a layer without a home: no card holds the tab to select it in, so the layer is shown and
// stands above the other layers, and it stays a layer (docs/spec/plugins.md#layers).
func (s *Shell) showLooseLayer(entry *layerEntry) error {
	if !entry.shown {
		if err := s.markLayer(entry, &layout.LayerMark{Frame: entry.frame, Shown: true}); err != nil {
			return err
		}
	}
	s.raiseLayer(entry.tab.ID)
	s.settle()
	return nil
}

// layerOf returns the layer of the shown space whose tab is tab, or nil.
func (s *Shell) layerOf(tab string) *layerEntry {
	for _, entry := range s.shownLayers() {
		if entry.tab.ID == tab {
			return entry
		}
	}
	return nil
}

// markLayer changes the mark of the layer entry in the data of its home card, or in the list of the layers without a home, to mark, and
// takes the mark away for nil.
func (s *Shell) markLayer(entry *layerEntry, mark *layout.LayerMark) error {
	if entry.home == "" {
		index := s.looseIndex(entry.tab.ID)
		if index < 0 {
			return fmt.Errorf("no tab %s", entry.tab.ID)
		}
		layers := slices.Clone(s.looseLayers)
		layers[index].Rest = maps.Clone(layers[index].Rest)
		layers[index].SetLayer(mark)
		s.looseLayers = layers
		return nil
	}
	data, err := s.cardData(entry.home)
	if err != nil {
		return err
	}
	index := slices.IndexFunc(data.Tabs, func(tab layout.Tab) bool { return tab.ID == entry.tab.ID })
	if index < 0 {
		return fmt.Errorf("no tab %s", entry.tab.ID)
	}
	data.Tabs[index].SetLayer(mark)
	return s.storeCard(entry.home, data)
}

// layersOnAdopt returns the stored state of the space key as the plane adopts it: the first adoption of the space in this window closes
// every layer, so a window that opens a project shows its stored layers closed, and a space that the window shows again shows its layers
// as they were (docs/spec/projects.md#owned-members); a layer tab whose plugin is not loaded or does not declare the presentation layer
// loses its mark and is a tab of its card again. A layer without a home has no card to join, so it keeps its mark also while its plugin is
// not loaded or does not declare the presentation layer, and it stays closed then.
func (s *Shell) layersOnAdopt(state layout.State, loose []layout.Tab, key string) (layout.State, []layout.Tab, error) {
	first := !s.adoptedSpaces[key]
	if s.adoptedSpaces == nil {
		s.adoptedSpaces = map[string]bool{}
	}
	s.adoptedSpaces[key] = true
	layers := make([]layout.Tab, 0, len(loose))
	for _, tab := range loose {
		tab.Rest = maps.Clone(tab.Rest)
		unit := s.units[tab.Plugin]
		if mark := tab.Layer(); mark != nil && (first || unit == nil || !unit.Layer || len(unit.Composition) == 0) {
			mark.Shown = false
			tab.SetLayer(mark)
		}
		layers = append(layers, tab)
	}
	adopted, err := layout.WithCardData(state, func(_ string, raw json.RawMessage) (json.RawMessage, error) {
		data, err := layout.DecodeCardData(raw)
		if err != nil || data == nil {
			return raw, err
		}
		changed := false
		for index := range data.Tabs {
			mark := data.Tabs[index].Layer()
			if mark == nil {
				continue
			}
			if unit := s.units[data.Tabs[index].Plugin]; unit == nil || !unit.Layer || len(unit.Composition) == 0 {
				data.Tabs[index].SetLayer(nil)
				changed = true
			} else if first && mark.Shown {
				mark.Shown = false
				data.Tabs[index].SetLayer(mark)
				changed = true
			}
		}
		if !changed {
			return raw, nil
		}
		data.SettleActiveTab()
		return json.Marshal(data)
	})
	return adopted, layers, err
}

// layerTurn is the order of a layer: turn is the number of the place or of the last raise after which the layer stands above the layers
// of lower turns, and raise the number of its last raise, 0 while it was never raised.
type layerTurn struct {
	turn  int
	raise int
}

// orderOf returns the order of the layer whose tab is id, which a layer that this window did not place takes when the window first asks
// for it, in the order of core.grid.
func (s *Shell) orderOf(id string) layerTurn {
	if s.layerOrder == nil {
		s.layerOrder = map[string]layerTurn{}
	}
	order, ok := s.layerOrder[id]
	if !ok {
		s.layerTurns++
		order = layerTurn{turn: s.layerTurns}
		s.layerOrder[id] = order
	}
	return order
}

// layerRaise returns the raise of the seat of the surface id: the raise of a layer of the shown space, and 0 for every other surface.
func (s *Shell) layerRaise(id string) int {
	if s.layerOf(id) == nil {
		return 0
	}
	return s.orderOf(id).raise
}

// raiseLayer raises the shown layer of the shown space whose tab is id when another shown layer stands above it: the layer takes the next
// number of the window as its raise, and its host stands at the top of its layer (docs/spec/native-surfaces.md#surface-host-container).
func (s *Shell) raiseLayer(id string) {
	entry := s.layerOf(id)
	if entry == nil || !entry.shown {
		return
	}
	layers := s.shownLayers()
	for _, layer := range layers {
		s.orderOf(layer.tab.ID)
	}
	turn := s.orderOf(id).turn
	above := false
	for _, layer := range layers {
		if layer.tab.ID != id && layer.shown && s.orderOf(layer.tab.ID).turn > turn {
			above = true
		}
	}
	if !above {
		return
	}
	s.layerTurns++
	s.layerOrder[id] = layerTurn{turn: s.layerTurns, raise: s.layerTurns}
	s.options.Invalidate()
}

// noLayer is the refusal of a tab that is no layer of the shown space.
func (s *Shell) noLayer(tab string) error {
	return fmt.Errorf("tab %s is no layer of window %s", tab, s.options.Name)
}

// placeLayer serves core.layer.place: a tab of a content card of the shown space stays at its place in its card, its home, as the tab of
// a shown layer at the frame, or at the default frame, or joins the content card home as its last tab and becomes its layer in the same
// step; on a layer it changes only the frame, whether it is shown and, with another home, its home. Every refusal comes before the tab
// moves.
func (s *Shell) placeLayer(value layerPlaceParam) (any, error) {
	// The frame is checked first, as every workbench checks it.
	frame := defaultLayerFrame
	if value.Frame != nil {
		checked, err := checkLayerFrame(value.Frame)
		if err != nil {
			return nil, err
		}
		frame = checked
	}
	if entry := s.layerOf(value.Tab); entry != nil {
		home := entry.home
		if value.Home != nil {
			named, err := s.layerHome(*value.Home, entry.home)
			if err != nil {
				return nil, err
			}
			home = named
		}
		mark := layout.LayerMark{Frame: entry.frame, Shown: entry.shown}
		if value.Frame != nil {
			mark.Frame = frame
		}
		if value.Shown != nil {
			mark.Shown = *value.Shown
		}
		if home != entry.home {
			// A layer that moves to another home leaves its former home as the move of a layer does, which keeps that card.
			if err := s.moveLayerHome(entry, home, mark); err != nil {
				return nil, err
			}
			s.settle()
		} else if mark.Frame != entry.frame || mark.Shown != entry.shown {
			if err := s.markLayer(entry, &mark); err != nil {
				return nil, err
			}
			s.settle()
		}
		return map[string]any{"tab": entry.tab.ID, "frame": mark.Frame}, nil
	}
	card, id, err := s.layoutTab(value.Tab)
	if err != nil {
		return nil, err
	}
	data, err := s.cardData(card)
	if err != nil {
		return nil, err
	}
	index := slices.IndexFunc(data.TabList(), func(tab layout.Tab) bool { return tab.ID == id })
	if index < 0 {
		return nil, fmt.Errorf("no tab %s", id)
	}
	tab := data.Tabs[index]
	if unit := s.units[tab.Plugin]; unit == nil || !unit.Layer || len(unit.Composition) == 0 {
		return nil, fmt.Errorf("plugin %s does not declare the presentation layer", tab.Plugin)
	}
	home := card
	if value.Home != nil {
		if home, err = s.layerHome(*value.Home, card); err != nil {
			return nil, err
		}
	}
	// default: a card without a drawn active tab keeps none.
	kept := ""
	if home != card {
		// The tab joins home as core.layout.move {tab, card: home} takes it, and home keeps its selected tab, because the tab becomes a
		// layer before anything draws.
		target, err := s.homeData(home)
		if err != nil {
			return nil, err
		}
		if active := target.ActiveTab(); active != nil && !active.IsLayer() {
			kept = active.ID
		}
		if err := s.moveTab(id, layout.Target{home}, "centre", nil); err != nil {
			return nil, err
		}
		if data, err = s.cardData(home); err != nil {
			return nil, err
		}
		if index = slices.IndexFunc(data.TabList(), func(tab layout.Tab) bool { return tab.ID == id }); index < 0 {
			return nil, fmt.Errorf("no tab %s", id)
		}
	}
	// The tab stays at its place in its card, the home of the layer, which selects the tab that a close selects or, without another drawn
	// tab, draws the empty state; the surface of the tab stays held.
	data.Tabs[index].SetLayer(&layout.LayerMark{Frame: frame, Shown: value.Shown == nil || *value.Shown})
	if kept != "" {
		data.SelectTab(kept)
	}
	data.SettleActiveTab()
	// A layer that is placed stands above the layers placed before it.
	s.orderOf(id)
	s.layerTurns++
	s.layerOrder[id] = layerTurn{turn: s.layerTurns}
	if err := s.storeCard(home, data); err != nil {
		return nil, err
	}
	s.settle()
	return map[string]any{"tab": id, "frame": frame}, nil
}

// layerHome resolves the home that a place names for a layer whose tab is in the card from: a content card of the shown space, which the
// layout can change when it is another card.
func (s *Shell) layerHome(home, from string) (string, error) {
	card, err := s.layoutCard(home)
	if err != nil {
		return "", err
	}
	if s.isGroup(card) {
		return "", fmt.Errorf("card %s is a group card, not the home of a layer", card)
	}
	if card != from {
		if err := s.layoutChangeable(card); err != nil {
			return "", err
		}
	}
	return card, nil
}

// homeData is the data of the content card home, which an empty card stored without data holds as no tab.
func (s *Shell) homeData(home string) (*layout.CardData, error) {
	held, ok := s.findCard(home)
	if !ok {
		return nil, fmt.Errorf("no card %s", home)
	}
	data, err := layout.DecodeCardData(held.Data)
	if err != nil {
		return nil, fmt.Errorf("card %s: %w", home, err)
	}
	// default: an empty card stored without data holds no tab.
	if data == nil {
		data = &layout.CardData{}
	}
	return data, nil
}

// moveLayerHome takes the tab of the layer entry out of its home, which keeps its card and selects the tab that a close selects, or out of
// the list of the layers without a home, into home as its last tab with mark, and home keeps its selected tab.
func (s *Shell) moveLayerHome(entry *layerEntry, home string, mark layout.LayerMark) error {
	if _, err := s.homeData(home); err != nil {
		return err
	}
	tab := entry.tab
	tab.Rest = maps.Clone(tab.Rest)
	tab.SetLayer(&mark)
	if err := s.leaveLayerPlace(entry); err != nil {
		return err
	}
	target, err := s.homeData(home)
	if err != nil {
		return err
	}
	target.Tabs = append(target.TabList(), tab)
	return s.storeCard(home, target)
}

// moveLayerTab serves core.layout.move of the tab of a layer (docs/spec/plugins.md#layers): the layer ends and its tab record leaves its
// home card or the list of the layers without a home and joins card as its last tab, or keeps its place when card is its home, or joins a new card of the group card, or with a side a new card that a
// split of card toward the side makes, as a drop of the tab does; an empty card splits as every card does. The tab keeps its record and its surface id, so the view stays. A refusal
// keeps the layer, and a repeat finds the tab in its target as a move of the tab of a card does.
func (s *Shell) moveLayerTab(entry *layerEntry, value layoutMoveParam) (map[string]string, error) {
	card, err := s.layoutCard(value.Card)
	if err != nil {
		return nil, err
	}
	if err := s.layoutChangeable(card); err != nil {
		return nil, err
	}
	tab := entry.tab
	// A return into the home card keeps the place of the tab, which the card selects again.
	if value.Side == nil && card == entry.home {
		if err := s.markLayer(entry, nil); err != nil {
			return nil, err
		}
		if err := s.selectTab(tab.ID); err != nil {
			return nil, err
		}
		return map[string]string{"card": card, "tab": tab.ID}, nil
	}
	tab.Rest = maps.Clone(tab.Rest)
	tab.SetLayer(nil)
	// The tab leaves its place once the move is known to fit, so a refusal keeps the layer.
	leaveHome := func() error { return s.leaveLayerPlace(entry) }
	at := card
	switch {
	case value.Side != nil || s.isGroup(card):
		encoded, err := json.Marshal(tabData([]layout.Tab{tab}, tab.ID))
		if err != nil {
			return nil, err
		}
		zone := "centre"
		var born string
		if value.Side != nil {
			zone = *value.Side
			born, err = s.planes.Split(card, zone, encoded)
		} else {
			born, err = s.planes.AddCard(card, encoded)
		}
		if err != nil {
			return nil, fmt.Errorf("tab %s cannot move to the %s of %s", tab.ID, zone, card)
		}
		if err := leaveHome(); err != nil {
			return nil, err
		}
		at = born
	default:
		held, ok := s.findCard(card)
		if !ok {
			return nil, fmt.Errorf("no card %s", card)
		}
		data, err := layout.DecodeCardData(held.Data)
		if err != nil {
			return nil, fmt.Errorf("card %s: %w", card, err)
		}
		// default: an empty card stored without data holds no tab.
		if data == nil {
			data = &layout.CardData{}
		}
		if err := leaveHome(); err != nil {
			return nil, err
		}
		data.AppendTab(tab)
		if err := s.storeCard(card, data); err != nil {
			return nil, err
		}
	}
	// The select focuses the card and settles the plane, which seats the surface in the card.
	if err := s.selectTab(tab.ID); err != nil {
		return nil, err
	}
	return map[string]string{"card": at, "tab": tab.ID}, nil
}

// openLooseLayer serves core.layout.open with the presentation layer (docs/spec/plugins.md#layers), whose params the handler checked: it
// opens a tab of the plugin with the params as a layer without a home of the shown space at the end of its list, at the frame or at the
// default frame, shown unless shown is false, or takes the layer without a home that holds a tab of the plugin with the same params, so a
// second application answers the same tab. The answer names the tab and no card.
func (s *Shell) openLooseLayer(value layoutOpenParam) (map[string]string, error) {
	if value.Plugin == nil {
		return nil, fmt.Errorf("core.layout.open needs plugin or path")
	}
	known, err := s.knownPlugin(*value.Plugin)
	if err != nil {
		return nil, err
	}
	if unit := s.units[known.ID]; unit == nil || !unit.Layer || len(unit.Composition) == 0 {
		return nil, fmt.Errorf("plugin %s does not declare the presentation layer", known.ID)
	}
	frame := defaultLayerFrame
	if value.Frame != nil {
		if frame, err = checkLayerFrame(value.Frame); err != nil {
			return nil, err
		}
	}
	checked, err := checkTabParams(known, value.Params)
	if err != nil {
		return nil, err
	}
	want, err := jsonValue(checked)
	if err != nil {
		return nil, err
	}
	// default: an open without shown shows the layer.
	shown := value.Shown == nil || *value.Shown
	for _, entry := range s.shownLayers() {
		if entry.home != "" || entry.tab.Plugin != known.ID {
			continue
		}
		stored, err := jsonValue(entry.tab.Rest["params"])
		if err != nil {
			return nil, fmt.Errorf("the params of tab %s: %w", entry.tab.ID, err)
		}
		if !reflect.DeepEqual(stored, want) {
			continue
		}
		mark := layout.LayerMark{Frame: entry.frame, Shown: shown}
		if value.Frame != nil {
			mark.Frame = frame
		}
		if err := s.markLayer(entry, &mark); err != nil {
			return nil, err
		}
		s.settle()
		return map[string]string{"tab": entry.tab.ID}, nil
	}
	// The new tab takes its origin from the active tab of the focused card, as a new tab of that card does
	// (docs/spec/projects.md#tab-origin); a window without a focused card or without an active tab there has no source tab.
	var source *layout.Tab
	if s.focused != "" {
		if data, err := s.cardData(s.focused); err == nil && data != nil {
			source = data.ActiveTab()
		}
	}
	tab, err := s.newTabOf(known, source)
	if err != nil {
		return nil, err
	}
	if checked != nil {
		tab.Rest["params"] = checked
	}
	tab.SetLayer(&layout.LayerMark{Frame: frame, Shown: shown})
	s.looseLayers = append(slices.Clone(s.looseLayers), tab)
	// A layer that opens stands above the layers placed before it.
	s.orderOf(tab.ID)
	s.layerTurns++
	s.layerOrder[tab.ID] = layerTurn{turn: s.layerTurns}
	s.settle()
	return map[string]string{"tab": tab.ID}, nil
}

// moveLooseTab serves core.tab.move of the tab of a layer without a home: every move ends the layer by the rules of the move
// (docs/spec/plugins.md#layers). The centre and the strip of a card take the tab into it, at index for the strip, and an edge of a card
// splits it toward that side into a new card that holds the tab.
func (s *Shell) moveLooseTab(entry *layerEntry, card layout.Target, zone string, index *int) error {
	if len(card) == 0 {
		return fmt.Errorf("tab %s moves to no card", entry.tab.ID)
	}
	if !slices.Contains(tabZones, zone) {
		return fmt.Errorf("unknown zone %s", zone)
	}
	if index != nil && zone != "strip" {
		return fmt.Errorf("index is given with zone strip only")
	}
	if len(card) > 1 {
		return fmt.Errorf("tab %s moves to the %s of one card, not of %s", entry.tab.ID, zone, strings.Join(card, ", "))
	}
	switch zone {
	case "strip":
		target, err := s.layoutCard(card[0])
		if err != nil {
			return err
		}
		if s.isGroup(target) {
			return fmt.Errorf("card %s is a group and has no tab strip", target)
		}
		if index == nil {
			return fmt.Errorf("index is required with zone strip")
		}
		data, err := s.homeData(target)
		if err != nil {
			return err
		}
		if count := len(data.TabList()); *index < 0 || *index > count {
			return fmt.Errorf("index %d is outside the tabs of card %s, 0 to %d", *index, target, count)
		}
		if _, err := s.moveLayerTab(entry, layoutMoveParam{Tab: entry.tab.ID, Card: target}); err != nil {
			return err
		}
		if data, err = s.cardData(target); err != nil {
			return err
		}
		at := slices.IndexFunc(data.Tabs, func(tab layout.Tab) bool { return tab.ID == entry.tab.ID })
		if at < 0 {
			return fmt.Errorf("no tab %s", entry.tab.ID)
		}
		moving := data.Tabs[at]
		data.RemoveTab(moving.ID)
		data.InsertTabs(*index, moving)
		if err := s.storeCard(target, data); err != nil {
			return err
		}
		s.settle()
		return nil
	case "centre":
		_, err := s.moveLayerTab(entry, layoutMoveParam{Tab: entry.tab.ID, Card: card[0]})
		return err
	}
	side := zone
	_, err := s.moveLayerTab(entry, layoutMoveParam{Tab: entry.tab.ID, Card: card[0], Side: &side})
	return err
}

// layerDragging is the drag of the chip of the head of a layer: its tab, whether a move came after its start, the card of its drop
// target with the rectangle of that card on the plane, or none, and the last point of the drag in the window.
type layerDragging struct {
	tab     string
	moved   bool
	card    string
	preview *layout.Rect
	x, y    float64
}

type layerDragParam struct {
	Tab   string  `json:"tab"`
	X     float64 `json:"x"`
	Y     float64 `json:"y"`
	Phase string  `json:"phase"`
}

// status is the value of core.drag for the drag of the chip of a layer, which has no card and drops on the centre of a content card.
func (drag *layerDragging) status() dragStatus {
	status := dragStatus{Tab: drag.tab, Card: "", Moved: drag.moved, Preview: drag.preview, Layer: true}
	if drag.card != "" {
		status.Target = &dragTarget{Card: layout.Target{drag.card}, Zone: "centre"}
	}
	return status
}

// currentLayerDrag returns the drag of the chip of a layer, which ends with its layer and with a change of the shown space.
func (s *Shell) currentLayerDrag() *layerDragging {
	if s.layerDrag != nil && s.layerOf(s.layerDrag.tab) == nil {
		s.layerDrag = nil
	}
	return s.layerDrag
}

// layerDropCard returns the content card of the shown plane under the point x, y of the window, or "": a point inside the frame of a
// shown layer is over that layer, and a window sidebar and a place are no drop target (docs/spec/plugins.md#layers).
func (s *Shell) layerDropCard(x, y float64) (string, *layout.Rect) {
	within := func(left, top, width, height float64) bool {
		return x >= left && x < left+width && y >= top && y < top+height
	}
	for _, entry := range s.shownLayers() {
		if entry.shown && within(entry.frame.X, entry.frame.Y, entry.frame.Width, entry.frame.Height) {
			return "", nil
		}
	}
	origin := s.planeOrigin()
	for _, card := range s.contentCards() {
		if isPlace(card.ID) || layout.IsWindowSide(card.ID) {
			continue
		}
		rect, ok := s.cardRect(card.ID)
		if ok && rect.W > 0 && within(origin.X+rect.X, origin.Y+rect.Y, rect.W, rect.H) {
			return card.ID, &rect
		}
	}
	return "", nil
}

// dragLayer serves core.layer.drag: the drag of the chip of the layer follows the points that its view sends, the content card under
// the point is its drop target, a drop over a card moves the tab into it as core.layout.move does, and a drop over no card or a cancel
// keeps the layer.
func (s *Shell) dragLayer(value layerDragParam) (any, error) {
	if s.layerOf(value.Tab) == nil {
		return nil, s.noLayer(value.Tab)
	}
	if drag := s.currentLayerDrag(); value.Phase != "start" && (drag == nil || drag.tab != value.Tab) {
		return nil, fmt.Errorf("tab %s is not dragged", value.Tab)
	}
	none := map[string]any{"tab": value.Tab, "card": nil}
	if value.Phase == "cancel" {
		s.layerDrag = nil
		s.options.Invalidate()
		return none, nil
	}
	card, rect := s.layerDropCard(value.X, value.Y)
	if value.Phase == "drop" {
		s.layerDrag = nil
		s.options.Invalidate()
		if card == "" {
			return none, nil
		}
		moved, err := s.moveLayoutTab(layoutMoveParam{Tab: value.Tab, Card: card})
		if err != nil {
			return nil, err
		}
		return map[string]any{"tab": value.Tab, "card": moved["card"]}, nil
	}
	s.layerDrag = &layerDragging{tab: value.Tab, moved: value.Phase == "move", card: card, preview: rect, x: value.X, y: value.Y}
	s.options.Invalidate()
	if card == "" {
		return none, nil
	}
	return map[string]any{"tab": value.Tab, "card": card}, nil
}

// showLayer serves core.layer.show and core.layer.hide: the layer is shown or hidden and keeps its view and its frame.
func (s *Shell) showLayer(value tabParam, shown bool) (any, error) {
	entry := s.layerOf(value.Tab)
	if entry == nil {
		return nil, s.noLayer(value.Tab)
	}
	if entry.shown != shown {
		if err := s.markLayer(entry, &layout.LayerMark{Frame: entry.frame, Shown: shown}); err != nil {
			return nil, err
		}
		// The settle stores the mark and gives the memory saver and the background the shown tabs, as a place does: a hidden layer is a
		// hidden tab (docs/spec/plugins.md#layers).
		s.settle()
	}
	return map[string]any{"tab": entry.tab.ID, "shown": shown}, nil
}

// offLayer serves core.layer.off: the layer ends with its tab as a close ends a tab. A tab with changes that are not saved is kept,
// because the question of a close stands at a card, which a layer has not.
func (s *Shell) offLayer(value tabParam) (any, error) {
	entry := s.layerOf(value.Tab)
	if entry == nil {
		return nil, s.noLayer(value.Tab)
	}
	if s.tabModified(entry.tab.ID) {
		return nil, fmt.Errorf("tab %s holds changes that are not saved", entry.tab.ID)
	}
	// The tab leaves its home card, which stays as it is, also without a tab, as it stood while the layer floated, or the list of the
	// layers without a home.
	if err := s.leaveLayerPlace(entry); err != nil {
		return nil, err
	}
	s.settleThen(s.droppedTabs([]string{entry.tab.ID}))
	return closed(true), nil
}

// layersStatus returns the value of core.layers: the layers of the shown space in the order of core.grid, then the layers without a home
// with the home null.
func (s *Shell) layersStatus() any {
	layers := s.shownLayers()
	list := make([]layerStatusEntry, 0, len(layers))
	cards := s.contentCards()
	activities := map[string]string{}
	if s.activity != nil {
		activities = s.activity.State().Tabs
	}
	for _, entry := range layers {
		var title *string
		if report := s.surfaces.reports[entry.tab.ID]; report != nil {
			title = optionalText(report.Title)
		}
		var home *string
		if slices.ContainsFunc(cards, func(card layout.Card) bool { return card.ID == entry.home }) {
			home = &entry.home
		}
		list = append(list, layerStatusEntry{Tab: entry.tab.ID, Plugin: entry.tab.Plugin, Title: title, Frame: entry.frame, Shown: entry.shown,
			Home: home, Activity: optionalText(activities[entry.tab.ID])})
	}
	return list
}

// drawLayerSeats seats the layers of the shown space: the surface of a shown layer stands at its frame, and the surface of a hidden layer
// is held with a seat that is not visible, unless the memory saver unloaded it, so the host keeps its view. The shown overlay of the tab of
// a layer takes the seat of the layer, and the tab keeps its surface out of sight, as under a card (docs/spec/plugins.md#tab-overlays).
func (s *Shell) drawLayerSeats(c *ui.Context) {
	if s.plane == nil || s.browsing || s.opened() == nil || s.settingsTabInFront() {
		return
	}
	for _, entry := range s.shownLayers() {
		id := entry.tab.ID
		unit := s.units[entry.tab.Plugin]
		if unit == nil || unit.Composition == nil || s.surfaces.detaching[id] {
			continue
		}
		// A layer whose stored params do not match its plugin shows the placeholder params and has no view
		// (docs/spec/plugins.md#plugins-that-are-not-loaded).
		if s.storedParamsProblem(entry.tab) != "" {
			continue
		}
		if _, stopped := s.surfaces.stopped(id); stopped {
			continue
		}
		surface := &heldSurface{tab: entry.tab, composition: unit.Composition}
		seated := surface
		if name := s.shownOverlay(entry.tab); name != "" {
			s.openOverlay(id, name)
			overlay, err := s.overlayHeld(entry.tab, name, layout.Rect{})
			if err != nil {
				s.fail(err)
				return
			}
			if _, stopped := s.surfaces.stopped(overlay.tab.ID); !stopped {
				seated = overlay
			}
		}
		if !entry.shown {
			if s.tabs == nil || !s.tabs.saver.Unloaded(id) {
				s.holdSurface(surface)
			}
			s.holdSurface(seated)
			continue
		}
		window, err := s.windowView()
		if err != nil {
			s.failWindowRead(err)
			return
		}
		box := DevicePixels(layout.Rect{X: entry.frame.X, Y: entry.frame.Y, W: entry.frame.Width, H: entry.frame.Height}, window.Scale)
		surface.box = box
		seated.box = box
		// The tab under a shown overlay is held without a seat, so it is not visible and keeps its view.
		s.holdSurface(surface)
		s.surfaces.drawn[seated.tab.ID] = box
		s.holdSurface(seated)
		// A spec surface has no view: the window draws its tree with the generated components in the frame of the layer.
		if s.spec != nil && s.spec.surfaces[seated.tab.ID] != nil {
			placedSlot(c, seated.tab.ID, float32(box.X), float32(box.Y), float32(box.W), float32(box.H), func() { s.drawSpec(c, seated.tab.ID) })
			continue
		}
		if view, key, ok := s.options.Element(seated.tab.ID); ok {
			placedView(c, view, key, float32(box.X), float32(box.Y), float32(box.W), float32(box.H))
		}
	}
}

// registerLayers registers the commands and the status of the layers.
func (s *Shell) registerLayers() {
	command(s, "core.layer.place", func(value layerPlaceParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.placeLayer(value)
	})
	command(s, "core.layer.show", func(value tabParam) (any, error) { return s.showLayer(value, true) })
	command(s, "core.layer.hide", func(value tabParam) (any, error) { return s.showLayer(value, false) })
	act(s, "core.layers.waiting", s.openWaitingLayers)
	act(s, "core.layers.folded", s.openFoldedLayers)
	command(s, "core.layer.off", s.offLayer)
	command(s, "core.layer.drag", func(value layerDragParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.dragLayer(value)
	})
	s.registry.Status("core.layers", s.layersStatus)
	// The view of a surface draws the layer frame in its document, and core registers its elements under that surface, because a
	// surface does not register a core element itself (docs/spec/exposure.md#surface-documents).
	type registerParam struct {
		Kind string `json:"kind"`
		Name string `json:"name"`
	}
	s.registry.CommandLaterOnSurface("core.exposure.register", func(raw json.RawMessage, surface string, answer func(any, error)) {
		value, err := params[registerParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.exposure.register: %w", err))
			return
		}
		if err := s.registry.RegisteredCore(surface, value.Kind, value.Name); err != nil {
			answer(nil, err)
			return
		}
		s.pushStatuses()
		answer(nil, nil)
	})
}

// layerDropLabel is the label of the drop target of a chip drag, which canvas 9 of Main.dc.html writes.
const layerDropLabel = "여기에 놓으면 이 카드의 탭"

// drawLayerDrop draws the drop target of the drag of the chip of a layer over the card under the point, with its label, and the chip
// ghost at the point, as canvas 9 of Main.dc.html draws them. The surface of mygo lies above the native views and paints both over them;
// they take no pointer, so they give no cover and the view under them keeps the pointer of the drag (docs/spec/native-surfaces.md#top-layer).
func (s *Shell) drawLayerDrop(c *ui.Context) {
	drag := s.currentLayerDrag()
	if drag == nil || s.plane == nil || s.browsing || s.opened() == nil || s.settingsTabInFront() {
		return
	}
	if rect := drag.preview; rect != nil {
		origin := s.planeOrigin()
		s.layerDropTarget(c, "core.layer.drop", layerDropLabel, func() {
			s.planeDropLabel(c, layerDropLabel)
		}, float32(origin.X+rect.X), float32(origin.Y+rect.Y), float32(rect.W), float32(rect.H))
	}
	entry := s.layerOf(drag.tab)
	// The ghost copies the chip, which names the tab by its plugin before the tab reports a title (docs/spec/plugins.md#layers).
	title := entry.tab.Plugin
	if report := s.surfaces.reports[drag.tab]; report != nil && report.Title != "" {
		title = report.Title
	}
	s.layerChipGhost(c, "core.layer.ghost", title, title, "settings-grip", func() {}, float32(drag.x), float32(drag.y), true)
}
