package workbench

import (
	"fmt"
	"slices"
)

// The layer icons of the status bar (docs/spec/external-sidebars.md#layer-icons): which layers of the shown space have an icon of
// their own, in which order and in which form, and which fold into the more chip of the folded icons, the one chip of every icon and the idle chip, for the room of the
// bar. The workbench measures the forms and the chips and draws what LayerIcons returns. docs/spec/cases/status-layers.json holds the
// shared cases, which packages/workbench/status-layers.js and packages/workbench-gpuikit/src/status_layers.rs run too.

// StatusLayer is a layer of the shown space as the status bar reads it: its tab, the title of the tab, whether it is shown, the
// activity and the note of its tab or nil, Since, the order in which the workbench received the change of its activity to running (a
// larger number is later), and Room, the name of the outermost group card that holds its home card, or nil.
type StatusLayer struct {
	Tab      string  `json:"tab"`
	Title    string  `json:"title"`
	Shown    bool    `json:"shown"`
	Activity *string `json:"activity"`
	Note     *string `json:"note"`
	Since    int64   `json:"since"`
	Room     *string `json:"room"`
}

// LayerIcon is an expanded icon: its tab and its form, full, short (the title in an ellipsis, no small text) or icon (the plugin icon
// and the dot).
type LayerIcon struct {
	Tab  string `json:"tab"`
	Form string `json:"form"`
}

// LayerMore is the more chip of the folded icons or the one chip of every icon: its text, whether it has the warn border, and the tabs of its list in the order of
// priority.
type LayerMore struct {
	Text  string   `json:"text"`
	Alert bool     `json:"alert"`
	Tabs  []string `json:"tabs"`
}

// IdleRoom is a room of the list of the idle chip: its name, or nil for the layers without a room, and its tabs.
type IdleRoom struct {
	Room *string  `json:"room"`
	Tabs []string `json:"tabs"`
}

// LayerIdle is the idle chip with the rooms of its list.
type LayerIdle struct {
	Text  string     `json:"text"`
	Rooms []IdleRoom `json:"rooms"`
}

// LayerIconsResult is what the bar draws: the stage (wide, short for step 1, fold for step 2, one for step 3), the expanded icons in
// order, the chip of the folded icons or nil, and the idle chip or nil.
type LayerIconsResult struct {
	Stage string      `json:"stage"`
	Icons []LayerIcon `json:"icons"`
	More  *LayerMore  `json:"more"`
	Idle  *LayerIdle  `json:"idle"`
}

// activityOf is the activity of a layer, or "" without one.
func activityOf(layer StatusLayer) string {
	if layer.Activity == nil {
		return ""
	}
	return *layer.Activity
}

// expandedLayer tells whether a layer has an icon of its own: an activity attention, running or failed, or shown.
func expandedLayer(layer StatusLayer) bool {
	switch activityOf(layer) {
	case "attention", "running", "failed":
		return true
	}
	return layer.Shown
}

// layerRank is the priority of an expanded layer: attention, then shown, then running, then failed.
func layerRank(layer StatusLayer) int {
	switch {
	case activityOf(layer) == "attention":
		return 0
	case layer.Shown:
		return 1
	case activityOf(layer) == "running":
		return 2
	}
	return 3
}

// keptLayer tells whether a layer keeps its icon in full through steps 1 and 2.
func keptLayer(layer StatusLayer) bool { return activityOf(layer) == "attention" || layer.Shown }

// LayerIcons gives the layer icons of the bar for layers in the order of core.layers. icon gives the width of the form full, short or
// icon of the icon of a tab and chip the width of a chip; gap is the distance between two items and width the room of the bar.
func LayerIcons(layers []StatusLayer, icon func(tab, form string) float32, chip func(text string) float32, gap, width float32) LayerIconsResult {
	var expanded []StatusLayer
	var folded []StatusLayer
	for _, layer := range layers {
		if expandedLayer(layer) {
			expanded = append(expanded, layer)
		} else {
			folded = append(folded, layer)
		}
	}
	// SortStableFunc keeps the order of core.layers among layers of one rank, except that the running layers stand latest first.
	slices.SortStableFunc(expanded, func(a, b StatusLayer) int {
		if ra, rb := layerRank(a), layerRank(b); ra != rb {
			return ra - rb
		}
		if layerRank(a) == 2 && a.Since != b.Since {
			if a.Since > b.Since {
				return -1
			}
			return 1
		}
		return 0
	})
	idle := idleChip(folded)
	fits := func(icons []LayerIcon, more *LayerMore) bool {
		var sum float32
		items := len(icons)
		for _, item := range icons {
			sum += icon(item.Tab, item.Form)
		}
		for _, text := range []*string{chipText(more), idleText(idle)} {
			if text != nil {
				sum += chip(*text)
				items++
			}
		}
		return sum+gap*float32(max(0, items-1)) <= width
	}
	answer := func(stage string, icons []LayerIcon, more *LayerMore) LayerIconsResult {
		return LayerIconsResult{Stage: stage, Icons: icons, More: more, Idle: idle}
	}

	forms := make([]LayerIcon, len(expanded))
	for at, layer := range expanded {
		forms[at] = LayerIcon{Tab: layer.Tab, Form: "full"}
	}
	if len(expanded) == 0 || fits(forms, nil) {
		return answer("wide", forms, nil)
	}
	// Step 1: the titles of the icons that are not kept end in an ellipsis, then from the lowest priority up they drop their titles.
	var open []int
	for at, layer := range expanded {
		if !keptLayer(layer) {
			open = append(open, at)
			forms[at].Form = "short"
		}
	}
	if fits(forms, nil) {
		return answer("short", forms, nil)
	}
	for index := len(open) - 1; index >= 0; index-- {
		forms[open[index]].Form = "icon"
		if fits(forms, nil) {
			return answer("short", forms, nil)
		}
	}
	// Step 2: from the lowest priority up the icons that are not kept fold into the more chip.
	foldedAt := map[int]bool{}
	for index := len(open) - 1; index >= 0; index-- {
		foldedAt[open[index]] = true
		icons := []LayerIcon{}
		tabs := []string{}
		for at, form := range forms {
			if foldedAt[at] {
				tabs = append(tabs, form.Tab)
			} else {
				icons = append(icons, form)
			}
		}
		more := &LayerMore{Text: fmt.Sprintf("진행 +%d", len(tabs)), Tabs: tabs}
		if fits(icons, more) {
			return answer("fold", icons, more)
		}
	}
	// Step 3: every icon folds into one chip.
	attention := 0
	tabs := make([]string, len(expanded))
	for at, layer := range expanded {
		tabs[at] = layer.Tab
		if activityOf(layer) == "attention" {
			attention++
		}
	}
	text := fmt.Sprintf("진행 +%d", len(expanded)-attention)
	if attention > 0 {
		text = fmt.Sprintf("확인 %d · %s", attention, text)
	}
	return answer("one", []LayerIcon{}, &LayerMore{Text: text, Alert: attention > 0, Tabs: tabs})
}

// chipText is the text of the chip of the folded icons, or nil without the chip.
func chipText(more *LayerMore) *string {
	if more == nil {
		return nil
	}
	return &more.Text
}

// idleText is the text of the idle chip, or nil without the chip.
func idleText(idle *LayerIdle) *string {
	if idle == nil {
		return nil
	}
	return &idle.Text
}

// idleChip is the idle chip of the folded layers with their rooms in the order of first appearance, the layers without a room last.
func idleChip(folded []StatusLayer) *LayerIdle {
	if len(folded) == 0 {
		return nil
	}
	rooms := []IdleRoom{}
	var unnamed *IdleRoom
	for _, layer := range folded {
		if layer.Room == nil {
			if unnamed == nil {
				unnamed = &IdleRoom{Tabs: []string{}}
			}
			unnamed.Tabs = append(unnamed.Tabs, layer.Tab)
			continue
		}
		at := slices.IndexFunc(rooms, func(room IdleRoom) bool { return *room.Room == *layer.Room })
		if at < 0 {
			room := *layer.Room
			rooms = append(rooms, IdleRoom{Room: &room, Tabs: []string{}})
			at = len(rooms) - 1
		}
		rooms[at].Tabs = append(rooms[at].Tabs, layer.Tab)
	}
	if unnamed != nil {
		rooms = append(rooms, *unnamed)
	}
	return &LayerIdle{Text: fmt.Sprintf("대기 %d", len(folded)), Rooms: rooms}
}
