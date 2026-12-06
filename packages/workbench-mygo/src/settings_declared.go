package workbench

import (
	"encoding/json"
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"unicode/utf16"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The renderer of a declared settings page (docs/spec/settings.md#declarations), the mygo form of packages/workbench/settings-declared.js.
// A page builds its sections in declaration order, each a group with its boundary label and description, and each item a row with the
// control of the component that the item names (docs/spec/settings.md#controls). The page has no controls of its own.

// DeclaredPage is a settings page of a declaration: its sections in order.
type DeclaredPage struct {
	ID          string `json:"id"`
	Label       string `json:"label"`
	Description string `json:"description"`
	// Icon is the declared design icon of the page in the menu, set for a page whose menu entry takes it from this declaration.
	Icon     string            `json:"icon"`
	Sections []DeclaredSection `json:"sections"`
}

// DeclaredSection is a section of a declared page: its boundary label, its description and its items in order.
type DeclaredSection struct {
	ID          string         `json:"id"`
	Label       string         `json:"label"`
	Description string         `json:"description"`
	Items       []DeclaredItem `json:"items"`
	// Rules are the rules over the Slider items of the section, whose lines show under its box (docs/spec/settings.md#controls).
	Rules []DeclaredRule `json:"rules"`
}

// DeclaredRule is one rule of a section. minBelowMax names the Slider items Min and Max, and inRange names the Slider item Key and the
// range of Min and Max; Fix says that its line has the fix button, which runs core.settings.change with the value cut to the range.
type DeclaredRule struct {
	Rule string `json:"rule"`
	Min  string `json:"min"`
	Max  string `json:"max"`
	Key  string `json:"key"`
	Fix  bool   `json:"fix"`
}

// DeclaredRowControl is one control of the row of an Order item: the switch of each side (Toggle), or the select of the link of the
// side to a set of the source Select with the place Prefix (docs/spec/settings.md#order-rows).
type DeclaredRowControl struct {
	Toggle bool
	Select string
	Prefix string
}

// UnmarshalJSON reads the row control of a declaration: the text toggle, or an object that names the select source.
func (c *DeclaredRowControl) UnmarshalJSON(data []byte) error {
	var name string
	if err := json.Unmarshal(data, &name); err == nil {
		if name != "toggle" {
			return fmt.Errorf("row control %q is not toggle or a select object", name)
		}
		c.Toggle = true
		return nil
	}
	var object struct {
		Select string `json:"select"`
		Prefix string `json:"prefix"`
	}
	if err := json.Unmarshal(data, &object); err != nil {
		return fmt.Errorf("row control %s is neither toggle nor a select object: %w", data, err)
	}
	if object.Select == "" {
		return fmt.Errorf("row control %s names no select source", data)
	}
	c.Select, c.Prefix = object.Select, object.Prefix
	return nil
}

// declaredText is the text of a declared value: a text as it is, and a number in the form that the declaration writes it.
func declaredText(value any) string {
	if number, ok := value.(float64); ok {
		return sok.JSNumber(number)
	}
	return fmt.Sprint(value)
}

// DeclaredValue is a value of a choice item, with its label and the optional hint that its list shows after the label. A value is a
// text or a number, as the declaration writes it (the text size steps are numbers).
type DeclaredValue struct {
	Value any    `json:"value"`
	Label string `json:"label"`
	Hint  string `json:"hint"`
}

// DeclaredItem is one item of a declared section: the component that draws it and the props of the component.
type DeclaredItem struct {
	Component   string          `json:"component"`
	Label       string          `json:"label"`
	Description string          `json:"description"`
	Key         string          `json:"key"`
	Values      []DeclaredValue `json:"values"`
	Min         float64         `json:"min"`
	Max         float64         `json:"max"`
	// Step is the declared step of a Number, a positive integer; nil when the item declares none, which steps by 1.
	Step      *int   `json:"step"`
	Unit      string `json:"unit"`
	Kind      string `json:"kind"`
	MaxLength int    `json:"maxLength"`
	Default   any    `json:"default"`
	Category  string `json:"category"`
	// Consumer is the plugin that reads a secret Text item; the secret kind is the only item that takes it.
	Consumer string `json:"consumer"`
	// WarnIf is the value of a choice that shows the warning line Warn under its control (docs/spec/settings.md#declarations).
	WarnIf any    `json:"warnIf"`
	Warn   string `json:"warn"`
	// Variant and Size are the form of a Button, Icon the declared icon before its label, IconOnly that the button is the square icon
	// button without a visible label, and Command the command of its press.
	Variant  string `json:"variant"`
	Size     string `json:"size"`
	Icon     string `json:"icon"`
	IconOnly bool   `json:"iconOnly"`
	Command  string `json:"command"`
	// DependsOn is the key of the switch of the same page whose off state disables the item, which is indented under it
	// (docs/spec/settings.md#dependency-and-validation-rules).
	DependsOn string `json:"dependsOn"`
	// Scope is "global" for an item whose key a project setting cannot override (docs/spec/settings.md#values).
	Scope string `json:"scope"`
	// RowControls are the controls of the row of an Order: the switch of each side and the link select.
	RowControls []DeclaredRowControl `json:"rowControls"`
	// Disabled says that the Button takes no press; a disabled Button may name no command.
	Disabled bool `json:"disabled"`
	// Placeholder is the empty text of a Search and a Text, and Remove says that the chips of a Chip have the × that runs Command with their value.
	Placeholder string `json:"placeholder"`
	Remove      bool   `json:"remove"`
	// Shortcut is the name of the shortcut hint of a Search: the command of one shortcuts.json entry.
	Shortcut string `json:"shortcut"`
	// Source is the status that a data component draws, such as the badges of a Badge, and Commands the commands of the actions of a
	// Status, whose rows run the first one.
	Source   string   `json:"source"`
	Commands []string `json:"commands"`
	// draft is the key of the text of a Search in the drafts of the tab: the plugin id, the page id and the position of the item among
	// the items of the page (docs/spec/settings.md#declarations). The page sets it before the item is drawn.
	draft string
	// inPlugin tells whether the item belongs to a plugin page: a Search of a plugin page is the element core.settings-tab.item-search
	// keyed by its command, and the menu field core.settings-tab.find is the core one (docs/spec/settings.md#controls).
	inPlugin bool
}

// declaredPage builds the groups of a declared page. The key of an item of a plugin page is local to the plugin and is stored as
// <plugin>.<key>. An item that its component refuses refuses the whole page, and the error names the page, the section and the item.
func (s *Shell) declaredPage(b *settingsBuilder, page DeclaredPage, plugin string) error {
	position := 0
	for _, section := range page.Sections {
		if len(section.Items) == 1 && section.Items[0].Component == "LookPreview" {
			// The preview of the cards is drawn as the box of the cards, without the card of the rows (docs/spec/settings.md#pages).
			b.model.groups = append(b.model.groups, settingsGroup{name: section.Label, preview: true})
			continue
		}
		rows := make([]settingsRow, 0, len(section.Items))
		var caption []*SettingsControl
		sideList := false
		bare := slices.ContainsFunc(section.Items, func(item DeclaredItem) bool { return item.Component == "SetList" })
		for i, item := range section.Items {
			item.draft = fmt.Sprintf("%s/%s/%d", plugin, page.ID, position)
			item.inPlugin = plugin != ""
			position++
			var itemRows []settingsRow
			var err error
			// The Order of a core page with row controls is the window sidebar list: its rows and the caption of its project reset
			// are drawn by the sidebar rows, as they were before the declaration (docs/spec/settings.md#order-rows).
			if item.Component == "Order" && plugin == "" && len(item.RowControls) > 0 {
				itemRows, caption, err = s.declaredSideRows(b, item)
				sideList = true
			} else {
				itemRows, err = s.declaredRows(b, item, plugin)
			}
			if err != nil {
				return fmt.Errorf("settings page %s, section %s, item %d: %w", page.ID, section.ID, i, err)
			}
			rows = append(rows, itemRows...)
		}
		ruleRows, err := s.sectionRules(b, section)
		if err != nil {
			return fmt.Errorf("settings page %s, section %s: %w", page.ID, section.ID, err)
		}
		rows = append(rows, ruleRows...)
		b.group(section.Label, section.Description, rows...)
		b.model.groups[len(b.model.groups)-1].bare = bare
		if sideList {
			keys, err := s.sideShortcuts()
			if err != nil {
				return fmt.Errorf("settings page %s, section %s: %w", page.ID, section.ID, err)
			}
			group := &b.model.groups[len(b.model.groups)-1]
			group.caption, group.keys, group.order = caption, keys, true
		}
	}
	return nil
}

// declaredSideRows are the rows of the Order of a core page with row controls: the sides in their stored order, with the set select of
// each side and, when the row controls name a toggle, the switch of each side (docs/spec/settings.md#order-rows).
func (s *Shell) declaredSideRows(b *settingsBuilder, item DeclaredItem) ([]settingsRow, []*SettingsControl, error) {
	list := sideList{order: item.Key}
	for _, control := range item.RowControls {
		if control.Toggle {
			list.switches = true
		}
		if control.Select != "" {
			if control.Select != "sidebar-sets" {
				return nil, nil, fmt.Errorf("order %s selects from %s, which the settings tab does not draw", item.Key, control.Select)
			}
			list.prefix = control.Prefix
		}
	}
	sets, err := s.settings.Sets(s.controlScope("links"))
	if err != nil {
		return nil, nil, err
	}
	links, err := s.settings.Links(s.controlScope("links"))
	if err != nil {
		return nil, nil, err
	}
	return s.sideRows(b, list, sets, links)
}

// sectionRules draws the rules of a section: the first failed rule shows its line, and a rule with the fix button adds the button to
// the rows of the section. A section whose rules hold shows no line (docs/spec/settings.md#controls).
func (s *Shell) sectionRules(b *settingsBuilder, section DeclaredSection) ([]settingsRow, error) {
	if len(section.Rules) == 0 {
		return nil, nil
	}
	where := "settings " + section.ID
	for _, rule := range section.Rules {
		failure, err := s.ruleFailure(section, rule)
		if err != nil {
			return nil, err
		}
		if failure == nil {
			continue
		}
		s.errors.Show(where, failure.text, "")
		if !failure.fix {
			return nil, nil
		}
		fix := b.small("fix", "core.settings-tab.fix", "범위 안으로 맞추기", "core.settings.change",
			map[string]any{"key": failure.key, "value": failure.value, "scope": inScope(s.settingsTab.scope)})
		return []settingsRow{{controls: []*SettingsControl{fix}, list: true}}, nil
	}
	s.errors.Hide(where)
	return nil, nil
}

// ruleFailure is the line of one failed rule: its text, and the fix of its key to the value that the fix button stores.
type ruleFailure struct {
	text  string
	fix   bool
	key   string
	value float64
}

// ruleFailure evaluates one rule over the shown values. It returns nil when the rule holds, and the line of the failure otherwise. A
// width that is not a number is shown as an error of the section and fails no rule.
func (s *Shell) ruleFailure(section DeclaredSection, rule DeclaredRule) (*ruleFailure, error) {
	switch rule.Rule {
	case "minBelowMax":
		minItem, err := sliderItem(section, rule.Min)
		if err != nil {
			return nil, err
		}
		maxItem, err := sliderItem(section, rule.Max)
		if err != nil {
			return nil, err
		}
		least, ok := s.shownNumber(section, rule.Min)
		if !ok {
			return nil, nil
		}
		most, ok := s.shownNumber(section, rule.Max)
		if !ok || least < most {
			return nil, nil
		}
		return &ruleFailure{text: fmt.Sprintf("%s(%s%s)이 %s(%s%s)보다 작아야 한다.", minItem.Label, valueText(least), minItem.Unit,
			maxItem.Label, valueText(most), maxItem.Unit)}, nil
	case "inRange":
		item, err := sliderItem(section, rule.Key)
		if err != nil {
			return nil, err
		}
		least, ok := s.shownNumber(section, rule.Min)
		if !ok {
			return nil, nil
		}
		most, ok := s.shownNumber(section, rule.Max)
		if !ok {
			return nil, nil
		}
		width, ok := s.shownNumber(section, rule.Key)
		if !ok || least >= most || (width >= least && width <= most) {
			return nil, nil
		}
		cut := min(most, max(least, width))
		return &ruleFailure{text: fmt.Sprintf("%s %s%s가 범위 %s–%s%s 밖이다.", item.Label, valueText(width), item.Unit,
			valueText(least), valueText(most), item.Unit), fix: rule.Fix, key: rule.Key, value: cut}, nil
	}
	return nil, fmt.Errorf("section %s has the unknown rule %s", section.ID, rule.Rule)
}

// sliderItem is the Slider item of key in the section; a rule that names another item is an error.
func sliderItem(section DeclaredSection, key string) (DeclaredItem, error) {
	for _, item := range section.Items {
		if item.Key == key && item.Component == "Slider" {
			return item, nil
		}
	}
	return DeclaredItem{}, fmt.Errorf("section %s has a rule over %s, which is no Slider item of it", section.ID, key)
}

// shownNumber is the shown number of key; a value that is not a number is shown as an error of the section.
func (s *Shell) shownNumber(section DeclaredSection, key string) (float64, bool) {
	value, err := typedSetting[float64](key, s.value(key))
	if err != nil {
		s.errors.Show("settings "+section.ID, err.Error(), "")
		return 0, false
	}
	return value, true
}

// pluginItemRows are the rows of the stored setting local of a plugin, drawn from the first item of its settings pages that declares the key.
func (s *Shell) pluginItemRows(b *settingsBuilder, plugin, local string) ([]settingsRow, error) {
	if loaded := s.loadedPlugin(plugin); loaded != nil {
		for _, page := range loaded.Settings {
			for _, section := range page.Sections {
				for _, item := range section.Items {
					if item.Key == local {
						return s.declaredRows(b, item, plugin)
					}
				}
			}
		}
	}
	return nil, fmt.Errorf("plugin %s declares no settings item of the key %s", plugin, local)
}

// declaredRows are the rows of one item, drawn with its component: one row, or one row per side of an Order. A row of a stored setting
// has its scope controls and its description; a plugin setting whose stored value names no loaded plugin shows its badge beside the
// choice (docs/spec/settings.md#plugins).
func (s *Shell) declaredRows(b *settingsBuilder, item DeclaredItem, plugin string) ([]settingsRow, error) {
	key := item.Key
	if key != "" && plugin != "" {
		key = plugin + "." + key
	}
	switch item.Component {
	case "SetupStatus":
		return s.setupStatusRows(b), nil
	case "AccountList":
		return s.accountListRows(b), nil
	case "SetList":
		return s.setListRows(b)
	case "PluginHead":
		return s.pluginHeadRows(b, item.Commands)
	case "InstalledList":
		return s.installedListRows(b, item.Commands)
	case "BrowseHead":
		return s.browseHeadRows(b, item.Commands), nil
	case "BrowseRow":
		return s.browseListRows(b, item.Commands), nil
	case "Theme":
		// Theme stores the theme of the application, so its key is the core key theme on every page.
		theme := s.themeRow(b, item.Label)
		theme.name, theme.description = item.Label, item.Description
		// The row names its key, so the project segment counts an overridden theme as the page counts it (docs/spec/settings.md#page-head).
		b.model.labels["theme"] = item.Label
		return []settingsRow{theme}, nil
	case "Chip":
		row, err := s.chipRow(b, item, plugin)
		return []settingsRow{row}, err
	case "Badge":
		row, err := s.badgeRow(b, item, plugin)
		return []settingsRow{row}, err
	case "Status":
		row, err := s.statusRows(b, item, plugin)
		return []settingsRow{row}, err
	case "Order":
		sides, err := s.orderRows(b, key)
		return []settingsRow{{name: item.Label, description: item.Description, key: key, wide: true, sides: sides}}, err
	case "Text":
		if item.Kind == "secret" {
			row, err := s.secretRow(b, item, plugin)
			return []settingsRow{row}, err
		}
	case "Toggle":
		// A Toggle that runs core.settings.debug is the debug switch, which shows the trace state rather than a stored setting
		// (docs/spec/settings.md#diagnostic-switch).
		if item.Command == "core.settings.debug" {
			return []settingsRow{s.debugRow(b, item)}, nil
		}
	}
	control, err := s.declaredControl(b, item, key)
	if err != nil {
		return nil, err
	}
	if key == "" {
		return []settingsRow{{name: item.Label, description: item.Description, controls: []*SettingsControl{control}}}, nil
	}
	row := s.row(b, item.Label, control)
	if id, missing := s.settings.Missing(key); missing {
		row.controls = append([]*SettingsControl{pluginBadge(b, id+" 필요", "warn")}, row.controls...)
	}
	// A global setting takes no press in the project scope and shows the badge Global only (docs/spec/settings.md#scope-of-a-control).
	// The row takes no press in its control area while it is disabled, as a dependent row does.
	if plugin == "" && s.settingsTab.scope == "project" && isGlobal(s.settings.Catalog.GlobalKeys, key) {
		row.disabled, control.Disabled = true, true
		row.controls = append(row.controls, b.add(SettingsControl{Name: "core.settings-tab.badge", Label: "전역 전용", tone: "neutral", kind: controlBadge}))
	}
	row.key, row.description = key, item.Description
	if item.DependsOn != "" {
		on, err := s.parentOn(item, plugin, key)
		if err != nil {
			return nil, err
		}
		row.indent = true
		if !on {
			row.disabled, control.Disabled = true, true
		}
	}
	// The warning line of a choice shows while its value equals warnIf (docs/spec/settings.md#declarations).
	if item.WarnIf != nil && s.value(key) == item.WarnIf {
		row.warn = item.Warn
	}
	b.model.declaredRows = append(b.model.declaredRows, row)
	return []settingsRow{row}, nil
}

// orderRows are the rows of an Order item: one row per side in the stored order, with its number, its name and the buttons ↑ and ↓,
// which store the whole new order (docs/spec/settings.md#order-rows).
func (s *Shell) orderRows(b *settingsBuilder, key string) ([]settingsRow, error) {
	order, ok := s.value(key).([]any)
	if !ok {
		return nil, fmt.Errorf("order %s is not a list: %v", key, s.value(key))
	}
	scope := s.controlScope(key)
	rows := make([]settingsRow, 0, len(order))
	for index, item := range order {
		side, ok := item.(string)
		if !ok {
			return nil, fmt.Errorf("order %s has a side that is not text: %v", key, item)
		}
		row := settingsRow{side: true, number: strconv.Itoa(index + 1), name: sideNames[side], key: key}
		row.controls = append(row.controls, orderButtons(b, key, order, index, scope)...)
		rows = append(rows, row)
	}
	return rows, nil
}

// parentOn is the state of the switch that the dependent item of key depends on. A dependent item is indented under its parent switch
// and takes no press while the parent is off; the parent of a plugin item is a key of the same plugin
// (docs/spec/settings.md#dependency-and-validation-rules).
func (s *Shell) parentOn(item DeclaredItem, plugin, key string) (bool, error) {
	parent := item.DependsOn
	if plugin != "" {
		parent = plugin + "." + parent
	}
	on, ok := s.value(parent).(bool)
	if !ok {
		return false, fmt.Errorf("the item %s depends on %s, which holds no switch value: %v", key, parent, s.value(parent))
	}
	return on, nil
}

// secretRow draws a Text item of kind secret: the masked field, the stored state of its key when a read or a command has reached it, and the
// buttons Set and Clear (docs/spec/settings.md#secret-settings). Enter in the field and Set run the set command with the typed text. On a
// platform without a keychain, once a keychain call answered its refusal, the field and both buttons are disabled and the description
// line shows the refusal in place of the declared description. A dependent secret item is the sub row of its switch, and its field and
// both buttons are disabled while the switch is off.
func (s *Shell) secretRow(b *settingsBuilder, item DeclaredItem, plugin string) (settingsRow, error) {
	key := plugin + "." + item.Key
	params := map[string]any{"plugin": plugin, "key": item.Key}
	controls := []*SettingsControl{b.add(SettingsControl{Name: "core.settings-tab.secret", Key: text(key), Value: text(""), Label: item.Placeholder, kind: controlText, masked: true, Command: settingCommand("core.settings.secret.set", params), param: "value"})}
	if state, known := s.secretStates[key]; known {
		label, tone := "설정 안 됨", "neutral"
		if state == "set" {
			label, tone = "설정됨", "ok"
		}
		controls = append(controls, b.add(SettingsControl{Name: "core.settings-tab.secret-state", Label: label, tone: tone, kind: controlBadge}))
	}
	controls = append(controls,
		b.add(SettingsControl{Name: "core.settings-tab.secret-set", Key: text(key), Label: "설정", kind: controlButton, Primary: true, small: true, draftValue: true, Command: settingCommand("core.settings.secret.set", params)}),
		b.add(SettingsControl{Name: "core.settings-tab.secret-clear", Key: text(key), Label: "지우기", kind: controlButton, small: true, Command: settingCommand("core.settings.secret.clear", params)}))
	row := settingsRow{name: item.Label, description: item.Description, key: key, controls: controls}
	off := false
	if item.DependsOn != "" {
		on, err := s.parentOn(item, plugin, key)
		if err != nil {
			return settingsRow{}, err
		}
		row.indent, off = true, !on
	}
	if s.secretRefusal != "" {
		row.description = s.secretRefusal
	}
	if off || s.secretRefusal != "" {
		row.disabled = true
		for _, control := range controls {
			control.Disabled = true
		}
	}
	return row, nil
}

// chipRow is the wide row of a Chip item: the label of the item over one chip per value with its label, and the ×
// of a removable chip, which runs the item command with the value of the chip (docs/spec/settings.md#controls). A Chip with source takes
// its values from the status of its source, and draws no chip while the source has no value (docs/spec/settings.md#declarations).
func (s *Shell) chipRow(b *settingsBuilder, item DeclaredItem, plugin string) (settingsRow, error) {
	row := settingsRow{name: item.Label, description: item.Description, wide: true}
	type chip struct {
		key, label string
		value      any
	}
	var chips []chip
	if item.Source == "" {
		for _, value := range item.Values {
			chips = append(chips, chip{key: declaredText(value.Value), label: value.Label, value: value.Value})
		}
	} else {
		entries, ok, err := s.sourceChips(b, item, plugin)
		if err != nil || !ok {
			return row, err
		}
		for _, entry := range entries {
			chips = append(chips, chip{key: entry.key, label: entry.label, value: entry.value})
		}
	}
	for _, each := range chips {
		control := b.add(SettingsControl{Name: "core.settings-tab.value-chip", Key: text(each.key), Label: each.label, kind: controlChip})
		if item.Remove {
			control.remove = b.add(SettingsControl{Name: "core.settings-tab.row-act", Key: text(each.key), Label: each.label + " 빼기",
				Command: settingCommand(item.Command, map[string]any{"value": each.value}), kind: controlButton})
		}
		row.controls = append(row.controls, control)
	}
	return row, nil
}

// stepValue is the step of a Number or a Slider: its declared step, a positive integer, or 1 when it declares none. A declared step below 1
// is refused with the component and the key (docs/spec/settings.md#declarations).
func (item DeclaredItem) stepValue(key string) (int, error) {
	if item.Step == nil {
		return 1, nil
	}
	if *item.Step < 1 {
		return 0, fmt.Errorf("the %s %s declares the step %d, which is not a positive integer", item.Component, key, *item.Step)
	}
	return *item.Step, nil
}

// declaredControl is the control of the component of an item, which stores its value under key.
func (s *Shell) declaredControl(b *settingsBuilder, item DeclaredItem, key string) (*SettingsControl, error) {
	// A Select of a category lists the loaded plugins of the category by name (docs/spec/plugins.md#plugin-categories).
	if item.Category != "" {
		var options [][2]string
		for _, plugin := range s.plugins {
			if slices.Contains(plugin.Categories, item.Category) {
				options = append(options, [2]string{plugin.ID, plugin.Name})
			}
		}
		return s.choosePlugin(b, key, options, s.value(key)), nil
	}
	switch item.Component {
	case "Toggle":
		return s.toggle(b, key), nil
	case "Segmented", "Select":
		if item.Component == "Segmented" && (len(item.Values) < 2 || len(item.Values) > 3) {
			return nil, fmt.Errorf("Segmented takes 2 or 3 values, and %s has %d", key, len(item.Values))
		}
		options := make([][2]string, 0, len(item.Values))
		hints := map[string]string{}
		for _, value := range item.Values {
			text := declaredText(value.Value)
			options = append(options, [2]string{text, value.Label})
			if value.Hint != "" {
				hints[text] = value.Hint
			}
		}
		// A core setting offers the choices that the settings store accepts, each with the label of its declared value, as the web
		// page offers them (docs/spec/settings.md#values); a declared value that the store does not accept is not offered.
		if !item.inPlugin {
			if accepted := s.settings.Catalog.choices(key); accepted != nil {
				offered := make([][2]string, 0, len(accepted))
				for _, choice := range accepted {
					index := slices.IndexFunc(options, func(option [2]string) bool { return option[0] == choice })
					if index < 0 {
						return nil, fmt.Errorf("the setting %s accepts the choice %s, which its item declares no label for", key, choice)
					}
					offered = append(offered, options[index])
				}
				options = offered
			}
		}
		// The component fixes the control, whatever the number of its values: a Select is a select box even for three values, and
		// the choice is drawn once, as the kind passed to choose decides which controls it adds to the tab.
		kind := controlSegment
		if item.Component == "Select" {
			kind = controlSelect
		}
		control, err := s.choose(b, key, options, valueText(s.value(key)), kind)
		if err != nil {
			return nil, err
		}
		control.hints = hints
		return control, nil
	case "Number":
		step, err := item.stepValue(key)
		if err != nil {
			return nil, err
		}
		return s.stepper(b, key, [2]float64{item.Min, item.Max}, item.Unit, step), nil
	case "Slider":
		step, err := item.stepValue(key)
		if err != nil {
			return nil, err
		}
		return s.slideStep(b, key, [2]float64{item.Min, item.Max}, item.Unit, float64(step)), nil
	case "Folder":
		// The folder is global: its button takes no press in the project scope, as the folder row of the workspace did.
		return s.folderControl(b, key, item.Command, s.controlScope(key) != "common"), nil
	case "Text":
		// The label of a text field is the placeholder that the empty field shows, as the Search and the input of set.text in web.
		if item.Kind == "address" {
			control := s.textField(b, key, 2048)
			control.mono = true
			control.validate = addressLine
			control.Label = item.Placeholder
			return control, nil
		}
		control := s.textField(b, key, item.MaxLength)
		control.Label = item.Placeholder
		return control, nil
	case "Search":
		// The typed text stays in the drafts of the tab under the key of the item, is never written to a file, and each change runs the
		// command with it as query.
		draft := item.draft
		placeholder := item.Placeholder
		if placeholder == "" {
			placeholder = item.Label
		}
		// A Search without a shortcut shows no hint.
		hint := ""
		if item.Shortcut != "" {
			var err error
			if hint, err = ShortcutText(s.options.Declared.Shortcuts, item.Shortcut); err != nil {
				return nil, err
			}
		}
		name, key := "core.settings-tab.find", text(draft)
		if item.inPlugin {
			name, key = "core.settings-tab.item-search", text(item.Command)
		}
		return b.add(SettingsControl{Name: name, Key: key, Value: text(s.settingsTab.drafts[draft]), Label: placeholder,
			Command: settingCommand(item.Command, nil), kind: controlText, param: "query", searchable: true, draft: draft, kbd: hint}), nil
	case "Button":
		// A disabled Button without a command has no command in its status (docs/spec/settings.md#controls).
		var command *ControlCommand
		if item.Command != "" {
			command = settingCommand(item.Command, nil)
		}
		control := b.add(SettingsControl{Name: "core.settings-tab.button", Label: item.Label, Command: command, kind: controlButton,
			Icon: item.Icon, Primary: item.Variant == "primary", Disabled: item.Disabled})
		control.small, control.variant, control.iconOnly = item.Size == "sm", item.Variant, item.IconOnly
		return control, nil
	}
	return nil, fmt.Errorf("component %s is not in the component set of the mygo renderer", item.Component)
}

// declaredDrawnComponents are the components of the set that the renderer of this file draws on a plugin page: the components whose source
// is a status that a plugin declares (docs/spec/settings.md#declarations).
var declaredDrawnComponents = []string{"Toggle", "Segmented", "Select", "Number", "Slider", "Text", "Button", "Theme", "Chip", "Search", "Order", "Badge", "Status", "Folder", "AccountList"}

// declaredCoreStatusComponents are the components whose source is a status of core. A plugin item reads only the statuses that its plugin
// declares, so a plugin page that names one is refused by name (docs/spec/settings.md#declarations).
var declaredCoreStatusComponents = []string{"LookPreview", "SetList", "SetupStatus", "PluginHead", "InstalledList", "BrowseHead", "BrowseRow", "PluginRow"}

// pluginSettingDefinitions lowers the keyed items of the settings pages of a plugin to the settings that they declare, in the order of
// the declaration; the settings store, the unit keys and the environment defaults read this one lowering. The key of a setting is the
// plugin id and the local key. A key that two items declare is refused by name (docs/spec/settings.md#declarations).
func pluginSettingDefinitions(plugin string, pages []DeclaredPage) ([]SettingDefinition, error) {
	var definitions []SettingDefinition
	declared := map[string]bool{}
	for _, page := range pages {
		if err := checkDrawn(plugin, page); err != nil {
			return nil, err
		}
		for _, section := range page.Sections {
			for _, item := range section.Items {
				// A Theme stores the core key theme, so it declares no setting of the plugin.
				if item.Key == "" || item.Component == "Theme" {
					continue
				}
				if declared[item.Key] {
					return nil, fmt.Errorf("plugin %s: setting %s is declared twice", plugin, item.Key)
				}
				definition, err := lowerDeclaredItem(plugin, item)
				if err != nil {
					return nil, err
				}
				declared[item.Key] = true
				definitions = append(definitions, definition)
			}
		}
	}
	return definitions, nil
}

// lowerDeclaredItem returns the setting of a keyed item of a plugin page in the value form that its component fixes
// (docs/spec/plugins.md#settings-declarations). A category belongs to a Select only, and a component that holds no value is refused by name.
func lowerDeclaredItem(plugin string, item DeclaredItem) (SettingDefinition, error) {
	definition := SettingDefinition{Key: plugin + "." + item.Key, Plugin: plugin, Label: item.Label, Description: item.Description,
		Default: item.Default}
	if item.Category != "" {
		if item.Component != "Select" {
			return SettingDefinition{}, fmt.Errorf("plugin %s: setting %s: a category belongs to a Select, not to %s", plugin, item.Key, item.Component)
		}
		definition.Type, definition.Category = "plugin", item.Category
		return definition, nil
	}
	switch item.Component {
	case "Toggle":
		definition.Type = "boolean"
	case "Segmented", "Select":
		definition.Type = "enum"
		for _, value := range item.Values {
			// A plugin setting names its values as text; a number is refused here, as the plugin contract states.
			text, ok := value.Value.(string)
			if !ok {
				return SettingDefinition{}, fmt.Errorf("plugin %s: setting %s: the value %v is not a text", plugin, item.Key, value.Value)
			}
			definition.Values = append(definition.Values, text)
		}
	case "Order":
		definition.Type = "order"
	case "Number", "Slider":
		definition.Type, definition.Minimum, definition.Maximum = "integer", item.Min, item.Max
	case "Folder":
		definition.Type = "folder"
	case "Text":
		if item.Kind == "address" {
			definition.Type = "address"
		} else if item.Kind == "secret" {
			if item.Consumer == "" {
				return SettingDefinition{}, fmt.Errorf("plugin %s: setting %s: a secret item names its consumer", plugin, item.Key)
			}
			definition.Type, definition.Consumer = "secret", item.Consumer
		} else {
			definition.Type, definition.MaxLength = "string", item.MaxLength
		}
	default:
		return SettingDefinition{}, fmt.Errorf("plugin %s: setting %s: component %s holds no setting", plugin, item.Key, item.Component)
	}
	return definition, nil
}

// checkDrawn returns the error of the first item of the page whose component the settings tab of mygo does not draw yet, or that is not a
// component of the set. The error names the plugin, the page, the item (its position among the items of the page) and the component.
func checkDrawn(plugin string, page DeclaredPage) error {
	position := 0
	for _, section := range page.Sections {
		for _, item := range section.Items {
			if slices.Contains(declaredCoreStatusComponents, item.Component) {
				return fmt.Errorf("settings: plugin %s page %s item %d: component %s reads a core status and is not allowed on a plugin page", plugin, page.ID, position, item.Component)
			}
			if !slices.Contains(declaredDrawnComponents, item.Component) {
				return fmt.Errorf("settings: plugin %s page %s item %d: component %s is not in the component set", plugin, page.ID, position, item.Component)
			}
			// A Button takes only the variants and sizes of the component, and runs its command unless it is disabled (docs/spec/settings.md#controls).
			if item.Component == "Button" && !slices.Contains([]string{"", "primary", "secondary", "ghost", "danger"}, item.Variant) {
				return fmt.Errorf("settings: plugin %s page %s item %d: variant %s is not a variant of Button", plugin, page.ID, position, item.Variant)
			}
			if item.Component == "Button" && !slices.Contains([]string{"", "md", "sm"}, item.Size) {
				return fmt.Errorf("settings: plugin %s page %s item %d: size %s is not a size of Button", plugin, page.ID, position, item.Size)
			}
			if item.Component == "Button" && item.Command == "" && !item.Disabled {
				return fmt.Errorf("settings: plugin %s page %s item %d: a Button without a command must be disabled", plugin, page.ID, position)
			}
			// A Search names the command that runs with its query, and a shortcut belongs to a Search alone; the spec's component table
			// gives these props, so a value outside them is refused by name, not dropped (docs/spec/settings.md#controls).
			if item.Component == "Search" && item.Command == "" {
				return fmt.Errorf("settings: plugin %s page %s item %d: component Search needs a command", plugin, page.ID, position)
			}
			if item.Component != "Search" && item.Shortcut != "" {
				return fmt.Errorf("settings: plugin %s page %s item %d: component %s takes no shortcut", plugin, page.ID, position, item.Component)
			}
			position++
		}
	}
	return nil
}

// addressRule is the address of a setting as the web checks it (packages/plugin-api/index.js isSettingAddress): an empty value, or an
// http or https address with a host and at most 2048 characters.
var addressRule = regexp.MustCompile(`(?i)^https?://[^/]`)

// addressLine is the line under an address field for a value: an address that does not match the rule shows the line of the web
// Text (ADDRESS_ERROR in packages/workbench/settings-components.js).
func addressLine(value string) string {
	if value == "" || len(utf16.Encode([]rune(value))) <= 2048 && addressRule.MatchString(value) {
		return ""
	}
	return "http:// 또는 https:// 로 시작"
}
