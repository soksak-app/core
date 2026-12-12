package workbench

import (
	"fmt"
	"slices"
)

// The layers of the status bar (docs/spec/plugins.md#layers, Status bar): a layer that is shown or whose activity is attention, running or
// failed keeps a button of its own, and the other layers, the idle layers, fold into the waiting button of their room, the home of a layer,
// the layers without a home forming one more room. The page and gpuikit fold the layers alike (docs/spec/cases/layer-status.json).

// FoldableLayer is what the folding reads of an entry of core.layers: its tab, whether it is shown, its home or nil and its activity or
// nil.
type FoldableLayer struct {
	Tab      string  `json:"tab"`
	Shown    bool    `json:"shown"`
	Home     *string `json:"home"`
	Activity *string `json:"activity"`
}

// FoldedRoom is the room of idle layers: the home of its layers or nil, and the layers in the order of core.layers.
type FoldedRoom struct {
	Room   *string
	Layers []FoldableLayer
}

// busyActivities are the activities that keep the button of a hidden layer.
var busyActivities = []string{"attention", "running", "failed"}

// idleLayer tells whether layer is idle: hidden and with the activity idle or none.
func idleLayer(layer FoldableLayer) bool {
	return !layer.Shown && (layer.Activity == nil || !slices.Contains(busyActivities, *layer.Activity))
}

// FoldLayers folds layers, the entries of core.layers in their order, into the layers that keep a button of their own and the rooms of
// the idle layers, in the order in which the first idle layer of each room stands in layers.
func FoldLayers(layers []FoldableLayer) ([]FoldableLayer, []FoldedRoom) {
	own := []FoldableLayer{}
	rooms := []FoldedRoom{}
	for _, layer := range layers {
		if !idleLayer(layer) {
			own = append(own, layer)
			continue
		}
		index := slices.IndexFunc(rooms, func(room FoldedRoom) bool { return sameRoom(room.Room, layer.Home) })
		if index < 0 {
			rooms = append(rooms, FoldedRoom{Room: layer.Home})
			index = len(rooms) - 1
		}
		rooms[index].Layers = append(rooms[index].Layers, layer)
	}
	return own, rooms
}

// sameRoom tells whether two rooms are one: both nil, or the same home.
func sameRoom(a, b *string) bool {
	return (a == nil && b == nil) || (a != nil && b != nil && *a == *b)
}

// roomName is the text of a room in a refusal: its home, or null for the layers without a home.
func roomName(room *string) string {
	if room == nil {
		return "null"
	}
	return *room
}

// foldedStatus folds the entries of core.layers of the shown space.
func (s *Shell) foldedStatus() ([]layerStatusEntry, []FoldedRoom) {
	entries := s.layersStatus().([]layerStatusEntry)
	foldable := make([]FoldableLayer, 0, len(entries))
	for _, entry := range entries {
		foldable = append(foldable, FoldableLayer{Tab: entry.Tab, Shown: entry.Shown, Home: entry.Home, Activity: entry.Activity})
	}
	own, rooms := FoldLayers(foldable)
	kept := make([]layerStatusEntry, 0, len(own))
	for _, layer := range own {
		kept = append(kept, entries[slices.IndexFunc(entries, func(entry layerStatusEntry) bool { return entry.Tab == layer.Tab })])
	}
	return kept, rooms
}

// roomParam is the parameter of core.layers.waiting: the room, a home card or nil for the layers without a home.
type roomParam struct {
	Room *string `json:"room"`
}

// waitingAnchor is the anchor key of the waiting button of the room room, which the status bar records as it draws it.
func waitingAnchor(room *string) string {
	if room == nil {
		return "core.statusbar.waiting/"
	}
	return "core.statusbar.waiting/" + *room
}

// openWaitingLayers serves core.layers.waiting: it opens under the waiting button of the room the menu of the idle layers of the room, and
// closes it when it is open there; a pick shows the layer. A room without an idle layer is refused.
func (s *Shell) openWaitingLayers(value roomParam) error {
	_, rooms := s.foldedStatus()
	index := slices.IndexFunc(rooms, func(room FoldedRoom) bool { return sameRoom(room.Room, value.Room) })
	if index < 0 {
		return fmt.Errorf("room %s holds no idle layer of window %s", roomName(value.Room), s.options.Name)
	}
	anchor := waitingAnchor(value.Room)
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		return fmt.Errorf("the status bar draws no 대기 button of room %s", roomName(value.Room))
	}
	if s.toggled(anchor) {
		return nil
	}
	entries := s.layersStatus().([]layerStatusEntry)
	items := make([]pickerItem, 0, len(rooms[index].Layers))
	for _, layer := range rooms[index].Layers {
		entry := entries[slices.IndexFunc(entries, func(entry layerStatusEntry) bool { return entry.Tab == layer.Tab })]
		// Each item is the layer, named by its title or else its plugin, with the icon of its plugin, as the layer button draws it.
		item := pickerItem{Key: layer.Tab, Name: entry.Plugin, Expose: "core.statusbar.waiting-item"}
		if entry.Title != nil {
			item.Name = *entry.Title
		}
		if plugin := s.loadedPlugin(entry.Plugin); plugin != nil {
			item.Icon = plugin.Icon
		}
		items = append(items, item)
	}
	layer, err := s.openPicker(fmt.Sprintf("대기 %d", len(items)), items, func(tab string) error {
		_, err := s.showLayer(tabParam{Tab: tab}, true)
		return err
	})
	if err != nil {
		return err
	}
	layer.anchor, layer.start = anchor, true
	return nil
}

// OverflowLayer is a layer button that keeps a button of its own, with the widths of its button with its full title, its elided title and
// its icon only.
type OverflowLayer struct {
	Tab      string  `json:"tab"`
	Activity *string `json:"activity"`
	Title    float64 `json:"title"`
	Short    float64 `json:"short"`
	Icon     float64 `json:"icon"`
}

// DrawnLayer is a drawn item of the layer buttons: the button of Tab in the form Form (title, short or icon), the progress button +N of the
// tabs Fold, or the check button A · +B of the tabs Lump with the count Attention of attention.
type DrawnLayer struct {
	Tab       string
	Form      string
	Fold      []string
	Lump      []string
	Attention int
}

// layerPriority is the priority of a layer button by its activity: attention first, then running, then failed, then the others.
func layerPriority(activity *string) int {
	if activity != nil {
		if index := slices.Index([]string{"attention", "running", "failed"}, *activity); index >= 0 {
			return index
		}
	}
	return 3
}

// attentionLayer tells whether the layer button needs the person.
func attentionLayer(layer OverflowLayer) bool {
	return layer.Activity != nil && *layer.Activity == "attention"
}

// OverflowLayers returns the drawn items of the layer buttons of the status bar for its room (docs/spec/plugins.md#layers, Status bar
// overflow): layers keep a button of their own in the order of core.layers, room is the width that the other items leave, gap the gap
// between two items, and fold the width of the progress button +N; the check button A · +B is the last step, drawn whatever its
// width. Each step is taken only while the step before does not fit.
func OverflowLayers(layers []OverflowLayer, room, gap, fold float64) []DrawnLayer {
	// The buttons stand in the order of their priority, and in the order of core.layers within one priority.
	sorted := slices.Clone(layers)
	slices.SortStableFunc(sorted, func(a, b OverflowLayer) int { return layerPriority(a.Activity) - layerPriority(b.Activity) })
	if len(sorted) == 0 {
		return []DrawnLayer{}
	}
	fits := func(widths []float64) bool {
		sum := gap * float64(max(0, len(widths)-1))
		for _, width := range widths {
			sum += width
		}
		return sum <= room
	}
	width := func(layer OverflowLayer, form string) float64 {
		switch form {
		case "title":
			return layer.Title
		case "short":
			return layer.Short
		}
		return layer.Icon
	}
	drawn := func(forms []string) []DrawnLayer {
		items := make([]DrawnLayer, 0, len(sorted))
		for index, layer := range sorted {
			items = append(items, DrawnLayer{Tab: layer.Tab, Form: forms[index]})
		}
		return items
	}
	for _, form := range []string{"title", "short"} {
		forms := make([]string, len(sorted))
		widths := make([]float64, len(sorted))
		for index, layer := range sorted {
			forms[index], widths[index] = form, width(layer, form)
		}
		if fits(widths) {
			return drawn(forms)
		}
	}
	// The buttons that need no person, from the lowest priority up, show their icons, then fold into the progress button +N; a button
	// of attention keeps its elided title.
	rest := []int{}
	for index, layer := range sorted {
		if !attentionLayer(layer) {
			rest = append(rest, index)
		}
	}
	kept := func(layer OverflowLayer) string {
		if attentionLayer(layer) {
			return "short"
		}
		return "icon"
	}
	for count := 1; count <= len(rest); count++ {
		icons := rest[len(rest)-count:]
		forms := make([]string, len(sorted))
		widths := make([]float64, len(sorted))
		for index, layer := range sorted {
			forms[index] = "short"
			if slices.Contains(icons, index) {
				forms[index] = "icon"
			}
			widths[index] = width(layer, forms[index])
		}
		if fits(widths) {
			return drawn(forms)
		}
	}
	for count := 1; count <= len(rest); count++ {
		folded := rest[len(rest)-count:]
		items := []DrawnLayer{}
		widths := []float64{}
		tabs := []string{}
		for index, layer := range sorted {
			if slices.Contains(folded, index) {
				tabs = append(tabs, layer.Tab)
				continue
			}
			items = append(items, DrawnLayer{Tab: layer.Tab, Form: kept(layer)})
			widths = append(widths, width(layer, kept(layer)))
		}
		if fits(append(widths, fold)) {
			return append(items, DrawnLayer{Fold: tabs})
		}
	}
	tabs := make([]string, 0, len(sorted))
	attention := 0
	for _, layer := range sorted {
		tabs = append(tabs, layer.Tab)
		if attentionLayer(layer) {
			attention++
		}
	}
	return []DrawnLayer{{Lump: tabs, Attention: attention}}
}
