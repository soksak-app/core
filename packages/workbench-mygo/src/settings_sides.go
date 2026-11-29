package workbench

import (
	"slices"
)

// The sidebar list of Workspace (docs/spec/settings.md#pages): one row per side in the order of sidebarOrder. Each row shows its
// number, its name, the badge of a project override and the caption of the shortcuts below the list, and its controls are the set
// select, the on/off switch and the order buttons, as packages/workbench/settings-sides.js draws them.

// sideFocusNote is the note of a window side that the workspace hides while the plugin links a set to it (docs/spec/settings.md#plugin-page).
const sideFocusNote = "포커스 동안만 보임"

// sideList says which setting list a sidebar list edits: the workspace list (sidebarOrder, with the switches of the sides) or the list of a
// plugin (<plugin>.win.order or <plugin>.card.order, without switches), whose links take the place prefix window- or card-.
type sideList struct {
	order    string
	prefix   string
	plugin   string
	switches bool
}

// sideRows builds the four rows of a sidebar list, the caption of the workspace list, and the reset buttons of the project overrides.
// Each row shows its number, its name, the badge of a project override, the set select, the switch of the workspace list, and the order
// buttons (docs/spec/settings.md#pages, docs/spec/settings.md#plugin-page).
func (s *Shell) sideRows(b *settingsBuilder, list sideList, sets []StoredSet, links []StoredLink) ([]settingsRow, []*SettingsControl, error) {
	scope := s.controlScope(list.order)
	order, ok := s.value(list.order).([]any)
	if !ok {
		return nil, nil, fmt.Errorf("sidebar order %s is not a list: %v", list.order, s.value(list.order))
	}
	inProject := s.settingsTab.scope == "project" && s.settings.Project() != ""
	var projectLinks, commonLinks []StoredLink
	if inProject && s.settings.Overridden("links") {
		var err error
		if projectLinks, err = s.settings.Links("project"); err != nil {
			return nil, nil, err
		}
		if commonLinks, err = s.settings.Links("common"); err != nil {
			return nil, nil, err
		}
	}
	rows := make([]settingsRow, 0, len(order)+2)
	for index, item := range order {
		side, ok := item.(string)
		if !ok {
			return nil, nil, fmt.Errorf("sidebar order %s has a side that is not text: %v", list.order, item)
		}
		place := list.prefix + side
		name := sideNames[side]
		row := settingsRow{side: true, number: strconv.Itoa(index + 1), name: name}
		// A window side that the workspace hides is shown only while the plugin is focused, when the plugin links a set to it.
		if !list.switches && strings.HasPrefix(place, "window-") {
			shown, ok := s.value(side).(bool)
			if !ok {
				return nil, nil, fmt.Errorf("sidebar switch %s is not a boolean: %v", side, s.value(side))
			}
			if !shown && linked(links, place, list.plugin) != "off" {
				row.note = sideFocusNote
			}
		}
		on := true
		if list.switches {
			value, ok := s.value(side).(bool)
			if !ok {
				return nil, nil, fmt.Errorf("sidebar switch %s is not a boolean: %v", side, s.value(side))
			}
			on = value
		}
		linkOverridden := inProject && s.settings.Overridden("links") && linked(projectLinks, place, list.plugin) != linked(commonLinks, place, list.plugin)
		// A row shows the badge <project> 값 when the project overrides its switch or its link; a row has no reset of its own
		// (docs/spec/settings.md#order-rows).
		if inProject && (linkOverridden || (list.switches && s.settings.Overridden(side))) {
			row.controls = append(row.controls, b.add(SettingsControl{Name: "core.settings-tab.override", Key: text("override:" + side),
				Label: s.opened().Title + " 값", kind: controlBadge, Tone: "acc"}))
		}
		if !inProject && list.switches {
			row.controls = append(row.controls, s.overrideControls(b, side, name)...)
		}
		// The project tab resets the switch of an overridden side in its row (docs/spec/settings.md#scope-of-a-control).
		if inProject && list.switches && s.settings.Overridden(side) {
			row.controls = append(row.controls, b.resetButton(side, name+" 전역 값으로 되돌리기"))
		}
		link, err := s.choose(b, "link:"+place+":"+list.plugin, s.setOptions(sets), linked(links, place, list.plugin), controlSelect)
		if err != nil {
			return nil, nil, err
		}
		// A side that is off keeps its stored link and shows the select disabled (docs/spec/settings.md#pages).
		link.Name, link.kind, link.Disabled = "core.settings-tab.link", controlSelect, list.switches && !on
		row.controls = append(row.controls, link)
		if list.switches {
			label := name + " 사이드바 보이기"
			b.model.labels[side] = label
			sw := s.toggle(b, side)
			sw.Name, sw.Label = "core.settings-tab.side", label
			row.controls = append(row.controls, sw)
		}
		row.controls = append(row.controls, orderButtons(b, list.order, order, index, scope)...)
		rows = append(rows, row)
	}
	var caption []*SettingsControl
	if inProject && list.switches {
		// The workspace list resets its overridden keys in one button: the side switches, the side links and the order, as
		// settings-sides.js does (docs/spec/settings.md#order-rows).
		var overridden []string
		var keys []string
		for _, side := range layout.SidebarSides {
			keys = append(keys, string(side))
		}
		keys = append(keys, "links", list.order)
		for _, key := range keys {
			if s.settings.Overridden(key) {
				overridden = append(overridden, key)
			}
		}
		if len(overridden) > 0 {
			rows = append(rows, settingsRow{controls: []*SettingsControl{b.small("reset:"+strings.Join(overridden, ","), "core.settings-tab.reset",
				s.opened().Title+" 값 지우기", "core.settings.reset", map[string]any{"keys": overridden, "scope": "project"})}})
		}
	}
	if inProject && !list.switches && s.settings.Overridden(list.order) {
		// The line under the card of a plugin list holds the badge of the project order and the reset of the order alone, as the
		// design's sideGridC draws it (docs/spec/settings.md#plugin-page).
		caption = []*SettingsControl{
			b.add(SettingsControl{Name: "core.settings-tab.override", Key: text("override:" + list.order), Label: s.opened().Title + " 순서", kind: controlBadge, tone: "acc"}),
			b.small("reset:"+list.order, "core.settings-tab.reset", "지우기", "core.settings.reset", map[string]any{"keys": []string{list.order}, "scope": "project"}),
		}
	}
	// The rows are the parts of one list keyed by its order, as sideList of settings-sides.js keys it, so the search finds the list.
	for i := range rows {
		rows[i].key = list.order
	}
	return rows, caption, nil
}

// orderButtons are the icon buttons settings-up and settings-down of the row at index of the order of key, titled Up and Down, which run
// core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.small(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "위로", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.Icon, up.iconOnly = "settings-up", true
	up.Disabled = index == 0
	down := b.small(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "아래로", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.Icon, down.iconOnly = "settings-down", true
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// orderButtons are the buttons ↑ and ↓ of the row at index of the order of key, which run core.settings.change with the whole new order;
// the ↑ of the first row and the ↓ of the last row are disabled.
func orderButtons(b *settingsBuilder, key string, order []any, index int, scope string) []*SettingsControl {
	up := b.button(fmt.Sprintf("order:%s:%d:up", key, index), "core.settings-tab.order", "↑", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index-1), "scope": scope})
	up.title = "위로"
	up.Disabled = index == 0
	down := b.button(fmt.Sprintf("order:%s:%d:down", key, index), "core.settings-tab.order", "↓", "core.settings.change",
		map[string]any{"key": key, "value": swapped(order, index, index+1), "scope": scope})
	down.title = "아래로"
	down.Disabled = index == len(order)-1
	return []*SettingsControl{up, down}
}

// swapped is the order with the entries at a and b exchanged, which the order buttons write. The button of the first row (up) and of
// the last row (down) is disabled and never runs, so its value is the order unchanged, which keeps the index in range.
func swapped(list []any, a, b int) []any {
	next := slices.Clone(list)
	if a >= 0 && b >= 0 && a < len(next) && b < len(next) {
		next[a], next[b] = next[b], next[a]
	}
	return next
}
