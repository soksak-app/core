package workbench

import (
	"encoding/json"
	"fmt"
	"math"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The layers of a window (docs/spec/plugins.md#layers): core.layer.place turns a tab of a content card of the shown space, whose plugin
// declares the presentation layer, into a layer, the tab surface itself in a floating frame over the cards. A layer belongs to a space of
// the window and keeps its tab record, so its surface, its view and its session stay. The stored layout keeps the tab of a layer in its
// home card, so its format does not change, and a space that is shown again takes its layers out of their cards again.

// layerEntry is one layer of a space: the tab record, its frame in points of the content of the window, whether it is shown, and the card
// that it left.
type layerEntry struct {
	tab   layout.Tab
	frame layerFrame
	shown bool
	home  string
}

// layerFrame is the frame of a layer, in points of the content of the window from its top-left corner.
type layerFrame struct {
	X      float64 `json:"x"`
	Y      float64 `json:"y"`
	Width  float64 `json:"width"`
	Height float64 `json:"height"`
}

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
	Tab   string           `json:"tab"`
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

// spaceKey is the key of the space of a project among the layers of the window: two projects may have spaces of the same id.
func spaceKey(project, space string) string { return project + "\x00" + space }

// shownSpaceKey is the key of the shown space, and "" while the window shows no plane.
func (s *Shell) shownSpaceKey() string {
	project := s.opened()
	if project == nil || s.plane == nil {
		return ""
	}
	return spaceKey(project.ID, s.planeSpace)
}

// shownLayers are the layers of the shown space in the order of their places.
func (s *Shell) shownLayers() []*layerEntry {
	key := s.shownSpaceKey()
	if key == "" {
		return nil
	}
	return s.layers[key]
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

// noLayer is the refusal of a tab that is no layer of the shown space.
func (s *Shell) noLayer(tab string) error {
	return fmt.Errorf("tab %s is no layer of window %s", tab, s.options.Name)
}

// placeLayer serves core.layer.place: a tab of a content card of the shown space leaves its card for a shown layer at the frame, or at
// the default frame, whose home is the card it left; on a layer it changes only the frame.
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
		if value.Frame != nil && frame != entry.frame {
			entry.frame = frame
			s.options.Invalidate()
		}
		if value.Shown != nil && *value.Shown != entry.shown {
			entry.shown = *value.Shown
			s.options.Invalidate()
		}
		return map[string]any{"tab": entry.tab.ID, "frame": entry.frame}, nil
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
	// The card selects the tab that a close selects, or becomes an empty card; the surface of the tab stays held.
	data.RemoveTab(id)
	data.SettleActiveTab()
	if err := s.storeCard(card, data); err != nil {
		return nil, err
	}
	if s.layers == nil {
		s.layers = map[string][]*layerEntry{}
	}
	key := s.shownSpaceKey()
	shown := value.Shown == nil || *value.Shown
	s.layers[key] = append(s.layers[key], &layerEntry{tab: tab, frame: frame, shown: shown, home: card})
	s.settle()
	return map[string]any{"tab": id, "frame": frame}, nil
}

// moveLayerTab serves core.layout.move of the tab of a layer (docs/spec/plugins.md#layers): the layer ends and its tab joins card as
// its last tab, or moves on from there as a drop of the tab on the centre of a group card or on the side of card does. The tab keeps
// its record and its surface id, so the view stays. A refusal puts the card and the layer back; a repeat finds the tab in its target
// as a move of the tab of a card does.
func (s *Shell) moveLayerTab(entry *layerEntry, value layoutMoveParam) (map[string]string, error) {
	card, err := s.layoutCard(value.Card)
	if err != nil {
		return nil, err
	}
	if err := s.layoutChangeable(card); err != nil {
		return nil, err
	}
	// The tab stands first in card, or in the first content card inside the group card.
	host := card
	if s.isGroup(card) {
		inside := s.planes.ContentInside(card)
		if len(inside) == 0 {
			return nil, fmt.Errorf("tab %s cannot move to the centre of %s", entry.tab.ID, card)
		}
		host = inside[0]
	}
	held, ok := s.findCard(host)
	if !ok {
		return nil, fmt.Errorf("no card %s", host)
	}
	before := slices.Clone(held.Data)
	data, err := s.cardData(host)
	if err != nil {
		return nil, err
	}
	key := s.shownSpaceKey()
	layers := s.layers[key]
	data.AppendTab(entry.tab)
	if err := s.storeCard(host, data); err != nil {
		return nil, err
	}
	s.layers[key] = slices.DeleteFunc(slices.Clone(layers), func(item *layerEntry) bool { return item == entry })
	if value.Side != nil || host != card {
		zone := "centre"
		if value.Side != nil {
			zone = *value.Side
		}
		if err := s.moveTab(entry.tab.ID, layout.Target{card}, zone, nil); err != nil {
			s.planes.SetData(host, before)
			s.layers[key] = layers
			s.settle()
			return nil, err
		}
	}
	at := s.cardOfTab(entry.tab.ID)
	// The select focuses the card and settles the plane, which seats the surface in the card.
	if err := s.selectTab(entry.tab.ID); err != nil {
		return nil, err
	}
	return map[string]string{"card": at, "tab": entry.tab.ID}, nil
}

// showLayer serves core.layer.show and core.layer.hide: the layer is shown or hidden and keeps its view and its frame.
func (s *Shell) showLayer(value tabParam, shown bool) (any, error) {
	entry := s.layerOf(value.Tab)
	if entry == nil {
		return nil, s.noLayer(value.Tab)
	}
	if entry.shown != shown {
		entry.shown = shown
		s.options.Invalidate()
	}
	return map[string]any{"tab": entry.tab.ID, "shown": entry.shown}, nil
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
	key := s.shownSpaceKey()
	s.layers[key] = slices.DeleteFunc(s.layers[key], func(item *layerEntry) bool { return item == entry })
	s.settleThen(s.droppedTabs([]string{entry.tab.ID}))
	return closed(true), nil
}

// layersStatus returns the value of core.layers: the layers of the shown space in the order of their places.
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

// storedWithLayers returns the stored form of the state of the shown space: the tab of each layer is the last tab of its home card, or of
// the focused card when its home is no content card of the space, or of the first content card, and it is selected only in a card
// without another tab, so the format of the layout does not change and a restart returns the tab of a layer as a tab.
func (s *Shell) storedWithLayers(state layout.State) (layout.State, error) {
	layers := s.shownLayers()
	if len(layers) == 0 {
		return state, nil
	}
	cards := s.contentCards()
	content := func(id string) bool {
		return id != "" && slices.ContainsFunc(cards, func(card layout.Card) bool { return card.ID == id })
	}
	held := map[string][]layout.Tab{}
	for _, entry := range layers {
		target := entry.home
		switch {
		case content(target):
		case content(s.focused):
			target = s.focused
		case len(cards) > 0:
			target = cards[0].ID
		default:
			continue
		}
		held[target] = append(held[target], entry.tab)
	}
	return layout.WithCardData(state, func(id string, raw json.RawMessage) (json.RawMessage, error) {
		tabs := held[id]
		if len(tabs) == 0 {
			return raw, nil
		}
		data, err := layout.DecodeCardData(raw)
		if err != nil || data == nil {
			return raw, err
		}
		alone := len(data.TabList()) == 0
		data.InsertTabs(len(data.TabList()), tabs...)
		if alone {
			data.SelectTab(tabs[0].ID)
		}
		return json.Marshal(data)
	})
}

// takeLayersOut returns the stored state of the space key without the tabs of its layers, which the stored layout holds in their cards.
func (s *Shell) takeLayersOut(state layout.State, key string) (layout.State, error) {
	layers := s.layers[key]
	if len(layers) == 0 {
		return state, nil
	}
	return layout.WithCardData(state, func(_ string, raw json.RawMessage) (json.RawMessage, error) {
		data, err := layout.DecodeCardData(raw)
		if err != nil || data == nil {
			return raw, err
		}
		taken := false
		for _, entry := range layers {
			if slices.ContainsFunc(data.TabList(), func(tab layout.Tab) bool { return tab.ID == entry.tab.ID }) {
				data.RemoveTab(entry.tab.ID)
				taken = true
			}
		}
		if !taken {
			return raw, nil
		}
		data.SettleActiveTab()
		return json.Marshal(data)
	})
}

// drawLayerSeats seats the layers of the shown space: the surface of a shown layer stands at its frame, and the surface of a hidden layer
// is held with a seat that is not visible, unless the memory saver unloaded it, so the host keeps its view.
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
		if _, stopped := s.surfaces.stopped(id); stopped {
			continue
		}
		surface := &heldSurface{tab: entry.tab, composition: unit.Composition}
		if !entry.shown {
			if s.tabs == nil || !s.tabs.saver.Unloaded(id) {
				s.holdSurface(surface)
			}
			continue
		}
		window, err := s.windowView()
		if err != nil {
			s.failWindowRead(err)
			return
		}
		box := DevicePixels(layout.Rect{X: entry.frame.X, Y: entry.frame.Y, W: entry.frame.Width, H: entry.frame.Height}, window.Scale)
		surface.box = box
		s.surfaces.drawn[id] = box
		s.holdSurface(surface)
		if view, key, ok := s.options.Element(id); ok {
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
	command(s, "core.layer.off", s.offLayer)
	s.registry.Status("core.layers", s.layersStatus)
}
