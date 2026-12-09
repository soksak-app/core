package workbench

import (
	"fmt"
	"slices"
	"strings"
)

// The page Sidebar sets (docs/spec/settings.md#pages): the set list with the section chips and the confirmation of a removal, and
// the editor of the edited set. Every change runs a declared command of the sets, and a removal runs core.settings-tab.confirm first.

// buildSets builds Sets from its declaration: the SetList item with the set rows, the editor of the edited set under its row and the
// button New set (docs/spec/settings.md#sidebar-sets).
func (s *Shell) buildSets(b *settingsBuilder) error {
	page, ok, err := s.settings.Catalog.declaredPage("sets")
	if err != nil {
		return err
	}
	if !ok {
		return fmt.Errorf("the workbench declaration has no settings page sets")
	}
	return s.declaredPage(b, page, "")
}

// setListRows are the rows of the SetList item: one row per set with the editor of the edited set under it, the button New set and the
// override row of the scope.
func (s *Shell) setListRows(b *settingsBuilder) ([]settingsRow, error) {
	w := &s.settingsTab
	scope := s.controlScope("sets")
	sets, err := s.settings.Sets(scope)
	if err != nil {
		return nil, err
	}
	links, err := s.settings.Links(scope)
	if err != nil {
		return nil, err
	}
	if !slices.ContainsFunc(sets, func(set StoredSet) bool { return set.ID == w.editing }) {
		w.editing = ""
	}
	rows := make([]settingsRow, 0, len(sets)+1)
	for _, set := range sets {
		row, err := s.setRow(b, set, links, scope)
		if err != nil {
			return nil, err
		}
		rows = append(rows, row)
		// The editor of the edited set follows its row, as the design's renderSets draws it (docs/spec/settings.md#sidebar-sets).
		if set.ID == w.editing {
			rows = append(rows, s.setEditorBody(b, set, scope)...)
		}
	}
	create := b.button("sets:create", "core.settings-tab.create", "새 세트", "core.settings.sets.create", map[string]any{"scope": scope})
	create.Icon = "settings-plus"
	// The button stands at its own width at the start of its line, as the design's div around it (docs/spec/settings.md#sidebar-sets).
	rows = append(rows, settingsRow{controls: []*SettingsControl{create}, list: true})
	if controls := s.overrideControls(b, "sets", "전역 세트 사용"); controls != nil {
		rows = append(rows, settingsRow{controls: controls})
	}
	return rows, nil
}

// setRow is the row of one set: its name, its layout, the sides and windows that use it, its section chips and its buttons.
func (s *Shell) setRow(b *settingsBuilder, set StoredSet, links []StoredLink, scope string) (settingsRow, error) {
	w := &s.settingsTab
	name := set.Title
	if name == "" {
		name = "(이름 없음)"
	}
	layout := "목록"
	if set.Layout == "tabs" {
		layout = "탭"
	}
	// The body (.set-set__body): the head line with the name, the neutral layout badge and the users, the line of the chips, which have
	// no × in the list, and one warning line per missing plugin.
	// The row is the element core.settings-tab.set-card of the set (docs/spec/settings.md#set-editor).
	b.element("core.settings-tab.set-card", set.ID, name)
	head := []*SettingsControl{
		b.add(SettingsControl{Key: text("set-title:" + set.ID), Label: name, kind: controlCaption, strong: true}),
		b.add(SettingsControl{Name: "core.settings-tab.badge", Key: text("badge:layout:" + set.ID), Label: layout, kind: controlBadge, tone: "neutral"}),
	}
	users, err := s.setUsers(set.ID, links, scope)
	if err != nil {
		return settingsRow{}, err
	}
	if len(users) > 0 {
		head = append(head, b.add(SettingsControl{Key: text("users:" + set.ID), Label: "· 쓰는 곳: " + strings.Join(users, ", "), kind: controlCaption, helpText: true, nameLine: true}))
	}
	chips := s.sectionChips(b, set, scope, false)
	if len(set.Sections) == 0 {
		chips = append(chips, b.add(SettingsControl{Key: text("empty:" + set.ID), Label: "섹션 없음", kind: controlCaption, helpText: true}))
	}
	lines := [][]*SettingsControl{head, chips}
	// The actions (.set-set__actions): core.settings-tab.edit, which reads done while the set is edited, and core.settings-tab.delete; the confirmation of a removal stands in their place.
	var actions []*SettingsControl
	switch {
	case w.confirm.kind == "set" && w.confirm.id == set.ID:
		actions = []*SettingsControl{
			b.add(SettingsControl{Key: text("confirm:" + set.ID), Label: confirmLine(users), kind: controlCaption, helpText: true}),
			withVariant(b.small("confirm-no:"+set.ID, "core.settings-tab.confirm-no", "취소", "core.settings-tab.confirm", map[string]any{"kind": "set", "id": set.ID, "answer": "no"}), "ghost"),
			withVariant(b.small("confirm-yes:"+set.ID, "core.settings-tab.confirm-yes", "삭제", "core.settings-tab.confirm", map[string]any{"kind": "set", "id": set.ID, "answer": "yes"}), "danger"),
		}
	case w.editing == set.ID:
		done := b.small("done:"+set.ID, "core.settings-tab.edit", "완료", "core.settings-tab.edit", map[string]any{"set": nil})
		done.Primary = true
		actions = []*SettingsControl{done}
	default:
		actions = []*SettingsControl{b.small("edit:"+set.ID, "core.settings-tab.edit", "편집", "core.settings-tab.edit", map[string]any{"set": set.ID})}
	}
	if w.confirm.kind != "set" || w.confirm.id != set.ID {
		actions = append(actions, withVariant(b.small("delete:"+set.ID, "core.settings-tab.delete", "삭제", "core.settings-tab.confirm",
			map[string]any{"kind": "set", "id": set.ID, "answer": "ask"}), "ghost"))
	}
	row := settingsRow{name: name, key: set.ID, lines: lines, controls: actions, card: true, current: w.editing == set.ID}
	return row, nil
}

// withVariant gives a button of the set card its variant (docs/spec/settings.md#controls).
func withVariant(control *SettingsControl, variant string) *SettingsControl {
	control.variant = variant
	return control
}

// confirmLine is the line of the confirmation of a removal: the links that use the set become Not in use.
func confirmLine(users []string) string {
	if len(users) > 0 {
		return "쓰는 곳은 “사용 안 함”이 된다."
	}
	return "삭제할까?"
}

// setUsers names the sides and the plugin windows that a link of the set places it on, then the cards that chose it per space of the
// projects that the scope covers (cardUses).
func (s *Shell) setUsers(set string, links []StoredLink, scope string) ([]string, error) {
	var users []string
	for _, link := range links {
		if link.Set != set {
			continue
		}
		if link.pluginID() == "" {
			users = append(users, sideNames[link.Place])
			continue
		}
		users = append(users, s.pluginNameOf(link.pluginID())+" 창 "+link.Place)
	}
	uses, err := s.cardUses(set, scope)
	if err != nil {
		return nil, err
	}
	for _, use := range uses {
		name := fmt.Sprintf("%s 카드 %d개", use.SpaceTitle, use.Cards)
		if scope == "common" {
			name = use.ProjectTitle + " · " + name
		}
		users = append(users, name)
	}
	return users, nil
}

// pluginNameOf is the name of a loaded plugin, or its id when no plugin is loaded under it.
func (s *Shell) pluginNameOf(id string) string {
	if plugin := s.loadedPlugin(id); plugin != nil {
		return plugin.Name
	}
	return id
}

// sectionChips are the chips of the sections of a set, each with its removal control when removable: the editor removes a section, and
// the list shows the chips alone. A section of a plugin that is not loaded has a
// dashed chip with its name struck through and the tooltip `<name>(<id>) plugin required` (docs/spec/plugins.md#missing-plugins).
func (s *Shell) sectionChips(b *settingsBuilder, set StoredSet, scope string, removable bool) []*SettingsControl {
	var controls []*SettingsControl
	for index, id := range set.Sections {
		chip := SettingsControl{Name: "core.settings-tab.value-chip", Key: text(fmt.Sprintf("chip:%s:%d", set.ID, index)), Label: s.sectionNames([]string{id})[0], kind: controlChip}
		if !s.sectionLoaded(id) {
			// silent: a section id is `<plugin id>.<name>` (docs/spec/plugins.md#sections); an id without a dot is shown as its own plugin in the missing line.
			plugin, _, _ := strings.Cut(id, ".")
			line := s.missingPluginLine(plugin)
			chip.missingTip = fmt.Sprintf("%s(%s) 플러그인 필요", line.Name, plugin)
		}
		controls = append(controls, b.add(chip))
		if !removable {
			continue
		}
		controls = append(controls, b.button(fmt.Sprintf("remove:%s:%d", set.ID, index), "core.settings-tab.row-act", "×", "core.settings.sets.row",
			map[string]any{"id": set.ID, "action": "remove", "index": index, "scope": scope}))
	}
	return controls
}

// sectionLoaded tells whether a loaded plugin registers the section.
func (s *Shell) sectionLoaded(id string) bool {
	for _, plugin := range s.plugins {
		for _, section := range plugin.Sections {
			if section.ID == id {
				return true
			}
		}
	}
	return false
}

// setEditorBody are the rows of the edited set: its name, its layout, its section chips, the select Add section… and the line with done.
func (s *Shell) setEditorBody(b *settingsBuilder, set StoredSet, scope string) []settingsRow {
	update := map[string]any{"id": set.ID, "scope": scope}
	title := b.add(SettingsControl{Name: "core.settings-tab.set-title", Key: text("title:" + set.ID), Value: text(set.Title), Command: settingCommand("core.settings.sets.update", update),
		kind: controlText, param: "title", maxLength: setTitleMax, validate: emptyNameLine})
	labels := map[string]string{"list": "목록", "tabs": "탭"}
	// The box of the Segmented of the layout holds its two segments (docs/spec/settings.md#set-editor).
	b.element("core.settings-tab.segmented", "layout:"+set.ID, "목록탭")
	// Each segment of the layout is a control of the status with the command of its layout, as each segment of the page is an element
	// (docs/spec/settings.md#status); the drawn Segmented is not a status entry, as choose draws a choice.
	for _, value := range []string{"list", "tabs"} {
		on := value == set.Layout
		b.add(SettingsControl{Name: "core.settings-tab.layout", Key: text("layout:" + set.ID), Label: labels[value], Value: text(value), On: &on,
			Command: settingCommand("core.settings.sets.update", map[string]any{"id": set.ID, "scope": scope, "layout": value}), kind: controlSegment})
	}
	layout := &SettingsControl{Name: "core.settings-tab.layout", Key: text("layout:" + set.ID), Value: text(set.Layout), Options: []string{"list", "tabs"},
		Command: settingCommand("core.settings.sets.update", update), kind: choiceKind(2), param: "layout", labels: labels}
	rows := []settingsRow{{name: "이름", controls: []*SettingsControl{title}}, {name: "배치", controls: []*SettingsControl{layout}}}
	chips := settingsRow{name: "섹션", list: true}
	chips.controls = append(chips.controls, s.sectionChips(b, set, scope, true)...)
	if len(set.Sections) == 0 {
		chips.description = "아직 섹션이 없다."
	}
	rows = append(rows, chips)
	rows = append(rows, settingsRow{controls: []*SettingsControl{s.sectionAdder(b, set, scope)}})
	rows = append(rows, settingsRow{description: "바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다.",
		controls: []*SettingsControl{b.small("done:"+set.ID, "core.settings-tab.edit", "완료", "core.settings-tab.edit", map[string]any{"set": nil})}})
	return rows
}

// sectionAdder is the select Add section…: its options are the registered sections that the set does not contain, each with its plugin.
func (s *Shell) sectionAdder(b *settingsBuilder, set StoredSet, scope string) *SettingsControl {
	labels := map[string]string{}
	hints := map[string]string{}
	var groups []OptionGroup
	var options []string
	for _, plugin := range s.plugins {
		group := OptionGroup{Label: plugin.Name}
		for _, section := range plugin.Sections {
			if slices.Contains(set.Sections, section.ID) {
				continue
			}
			group.Values = append(group.Values, section.ID)
			labels[section.ID] = section.Name
			hints[section.ID] = plugin.ID
		}
		if len(group.Values) > 0 {
			groups = append(groups, group)
			options = append(options, group.Values...)
		}
	}
	// The select takes no press once the set holds every registered section (docs/spec/settings.md).
	return b.add(SettingsControl{Name: "core.settings-tab.add", Key: text("add:" + set.ID), Label: "섹션 추가", Options: options, Groups: groups,
		Disabled: len(options) == 0, Command: settingCommand("core.settings.sets.row", map[string]any{"id": set.ID, "action": "add", "scope": scope}), kind: controlSelect, param: "section", labels: labels, hints: hints,
		prompt: "섹션 추가…"})
}

// emptyNameLine is the line under the name field of a set while its text is blank; the web Text draws the same line
// (packages/workbench/settings-components.js setTitle).
func emptyNameLine(value string) string {
	if strings.TrimSpace(value) == "" {
		return "이름이 필요하다."
	}
	return ""
}
