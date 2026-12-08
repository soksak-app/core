package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The layers of a window (docs/spec/plugins.md#layers): core.layer.place turns a tab of a content card of the shown space, whose plugin
// declares the presentation layer, into a layer, the tab surface itself in a floating frame over the cards. One model holds it: the tab
// stays in the data of its home card at its place with the mark layer {frame, shown}, which the stored layout and core.grid carry, so no
// second list of layers can disagree with the card. The card neither selects nor draws the tab; the surface keeps its id, its view and
// its session.

// layerEntry is one layer of the shown space as its home card holds it: the tab record, its frame in points of the content of the
// window, whether it is shown, and the card that holds it.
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
	return layers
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

// markLayer changes the mark of the layer entry in the data of its home card to mark, and takes the mark away for nil.
func (s *Shell) markLayer(entry *layerEntry, mark *layout.LayerMark) error {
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
// loses its mark and is a tab of its card again.
func (s *Shell) layersOnAdopt(state layout.State, key string) (layout.State, error) {
	first := !s.adoptedSpaces[key]
	if s.adoptedSpaces == nil {
		s.adoptedSpaces = map[string]bool{}
	}
	s.adoptedSpaces[key] = true
	return layout.WithCardData(state, func(_ string, raw json.RawMessage) (json.RawMessage, error) {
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
			s.options.Invalidate()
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

// moveLayerHome takes the tab of the layer entry out of its home, which keeps its card and selects the tab that a close selects, into
// home as its last tab with mark, and home keeps its selected tab.
func (s *Shell) moveLayerHome(entry *layerEntry, home string, mark layout.LayerMark) error {
	target, err := s.homeData(home)
	if err != nil {
		return err
	}
	former, err := s.cardData(entry.home)
	if err != nil {
		return err
	}
	tab := entry.tab
	tab.Rest = maps.Clone(tab.Rest)
	tab.SetLayer(&mark)
	former.RemoveTab(tab.ID)
	former.SettleActiveTab()
	if err := s.storeCard(entry.home, former); err != nil {
		return err
	}
	target.Tabs = append(target.TabList(), tab)
	return s.storeCard(home, target)
}

// moveLayerTab serves core.layout.move of the tab of a layer (docs/spec/plugins.md#layers): the layer ends and its tab record joins
// card as its last tab, or keeps its place when card is its home, or joins a new card of the group card, or with a side a new card that a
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
	// The tab leaves its home card once the move is known to fit, so a refusal keeps the layer.
	leaveHome := func() error {
		home, err := s.cardData(entry.home)
		if err != nil {
			return err
		}
		home.RemoveTab(tab.ID)
		home.SettleActiveTab()
		return s.storeCard(entry.home, home)
	}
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

// layerDragging is the drag of the chip of the head of a layer: its tab, whether a move came after its start, and the card of its drop
// target with the rectangle of that card on the plane, or none.
type layerDragging struct {
	tab     string
	moved   bool
	card    string
	preview *layout.Rect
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
	s.layerDrag = &layerDragging{tab: value.Tab, moved: value.Phase == "move", card: card, preview: rect}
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
		s.options.Invalidate()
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
	// The tab leaves its home card, which stays as it is, also without a tab, as it stood while the layer floated.
	home, err := s.cardData(entry.home)
	if err != nil {
		return nil, err
	}
	home.RemoveTab(entry.tab.ID)
	home.SettleActiveTab()
	if err := s.storeCard(entry.home, home); err != nil {
		return nil, err
	}
	s.settleThen(s.droppedTabs([]string{entry.tab.ID}))
	return closed(true), nil
}

// layersStatus returns the value of core.layers: the layers of the shown space in the order of core.grid.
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
	command(s, "core.layer.drag", func(value layerDragParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.dragLayer(value)
	})
	s.registry.Status("core.layers", s.layersStatus)
}
