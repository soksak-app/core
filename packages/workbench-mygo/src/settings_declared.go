package workbench

import (
	"fmt"
	"slices"
)

// DeclaredPage is a settings page of a declaration: its sections in order, each with its items, and each item names a component of the
// component set (docs/spec/settings.md#declarations).
type DeclaredPage struct {
	ID       string            `json:"id"`
	Label    string            `json:"label"`
	Sections []DeclaredSection `json:"sections"`
}

// DeclaredSection is a section of a declared page: its label and its items in order.
type DeclaredSection struct {
	ID    string         `json:"id"`
	Label string         `json:"label"`
	Items []DeclaredItem `json:"items"`
}

// DeclaredItem is one item of a declared section: the component that draws it, its label, its description and the setting key that it
// changes, with the value form that its component takes.
type DeclaredItem struct {
	Component   string          `json:"component"`
	Label       string          `json:"label"`
	Description string          `json:"description"`
	Key         string          `json:"key"`
	Values      []DeclaredValue `json:"values"`
	Min         float64         `json:"min"`
	Max         float64         `json:"max"`
	Kind        string          `json:"kind"`
	MaxLength   int             `json:"maxLength"`
	Default     any             `json:"default"`
	Category    string          `json:"category"`
	// Command, Placeholder and Shortcut belong to a Search item only: the command that runs for each change, the placeholder, and the
	// command of the shortcut that focuses the field.
	Command     string `json:"command"`
	Placeholder string `json:"placeholder"`
	Shortcut    string `json:"shortcut"`
}

// DeclaredValue is one value of a Segmented or Select item.
type DeclaredValue struct {
	Value string `json:"value"`
}

// declaredComponents maps each component of the set that draws a setting to the exposed element that it draws (docs/spec/settings.md#controls).
var declaredComponents = map[string]string{
	"Toggle":      "core.settings-tab.set",
	"Segmented":   "core.settings-tab.choice",
	"Select":      "core.settings-tab.choice",
	"Number":      "core.settings-tab.step",
	"Slider":      "core.settings-tab.step",
	"Text":        "core.settings-tab.text",
	"SetupStatus": "core.settings-tab.setup",
	"Search":      "core.settings-tab.find",
}

// declaredPendingComponents are the components of the set that the settings tab of mygo does not draw yet. A plugin page that names one
// is refused by name (dropUndrawn), and the checklist item F1250-4-13 draws each of them. A name in neither list is not a component.
var declaredPendingComponents = []string{"Badge", "Chip", "Order", "Theme", "Folder", "AccountList", "Button", "Status",
	"PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "Toast", "ChipOpen", "ChipClose",
	"ClosedHint", "Caption", "SearchHead", "PluginList", "BrowseCard", "SetConfirm", "SetEditor", "Menu", "MenuItem", "PageHead", "Foot",
	"MainColumn", "Pane"}

// declaredItemPlan is an item lowered to the exposed element of its component. A keyed item of a plugin page also carries the setting that
// its key declares, which the settings store, the unit and the page draw from.
type declaredItemPlan struct {
	label       string
	key         string
	exposure    string
	command     string
	placeholder string
	shortcut    string
	item        DeclaredItem
	definition  *SettingDefinition
	// draft is the key of the text of a Search item of a plugin page, the plugin, the page and the position of the item in the page.
	draft string
}

// declaredSectionPlan is a section lowered to its label and its item plans.
type declaredSectionPlan struct {
	label string
	items []declaredItemPlan
}

// planDeclaredPage lowers a page to its sections in declaration order. An item whose component is not in the component set refuses the
// whole page, and the error names the page, the section, the item and the component.
func planDeclaredPage(page DeclaredPage) ([]declaredSectionPlan, error) {
	plan := make([]declaredSectionPlan, 0, len(page.Sections))
	for _, section := range page.Sections {
		lowered := declaredSectionPlan{label: section.Label, items: make([]declaredItemPlan, 0, len(section.Items))}
		for i, item := range section.Items {
			exposure, ok := declaredComponents[item.Component]
			if !ok && !slices.Contains(declaredPendingComponents, item.Component) {
				return nil, fmt.Errorf("page %s, section %s, item %d: component %s is not in the component set", page.ID, section.ID, i, item.Component)
			}
			// A Search takes a command and a placeholder, and its shortcut names a shortcut; another component takes none of them, so
			// such a value is refused instead of being dropped.
			if item.Component != "Search" && (item.Command != "" || item.Placeholder != "" || item.Shortcut != "") {
				return nil, fmt.Errorf("page %s, section %s, item %d: component %s takes no command, placeholder or shortcut", page.ID, section.ID, i, item.Component)
			}
			if item.Component == "Search" && item.Command == "" {
				return nil, fmt.Errorf("page %s, section %s, item %d: component Search needs a command", page.ID, section.ID, i)
			}
			lowered.items = append(lowered.items, declaredItemPlan{label: item.Label, key: item.Key, exposure: exposure,
				command: item.Command, placeholder: item.Placeholder, shortcut: item.Shortcut, item: item})
		}
		plan = append(plan, lowered)
	}
	return plan, nil
}

// planPluginPages lowers the settings pages of a plugin to their plans and to the settings that its keyed items declare, in the order of
// the declaration. The key of a setting is the plugin id and the local key. A key that two items declare is refused by name, and so is
// an item whose component holds no setting (docs/spec/settings.md#declarations).
func planPluginPages(plugin string, pages []DeclaredPage) ([][]declaredSectionPlan, []SettingDefinition, error) {
	plans := make([][]declaredSectionPlan, 0, len(pages))
	var definitions []SettingDefinition
	declared := map[string]bool{}
	for _, page := range pages {
		if err := checkDrawn(plugin, page); err != nil {
			return nil, nil, err
		}
		plan, err := planDeclaredPage(page)
		if err != nil {
			return nil, nil, fmt.Errorf("plugin %s: %w", plugin, err)
		}
		position := 0
		for si := range plan {
			for i := range plan[si].items {
				item := &plan[si].items[i]
				current := position
				position++
				if item.item.Component == "Search" {
					item.draft = fmt.Sprintf("%s/%s/%d", plugin, page.ID, current)
					continue
				}
				if item.key == "" {
					continue
				}
				if declared[item.key] {
					return nil, nil, fmt.Errorf("plugin %s: setting %s is declared twice", plugin, item.key)
				}
				definition, drawn, err := lowerDeclaredItem(plugin, item.item)
				if err != nil {
					return nil, nil, err
				}
				if !drawn {
					continue
				}
				declared[item.key] = true
				item.definition = &definition
				definitions = append(definitions, definition)
			}
		}
		plans = append(plans, plan)
	}
	return plans, definitions, nil
}

// lowerDeclaredItem returns the setting of a keyed item of a plugin page in the value form that its component fixes
// (docs/spec/plugins.md#settings-declarations). A category belongs to a Select only, and a component that holds no value is refused by name.
func lowerDeclaredItem(plugin string, item DeclaredItem) (SettingDefinition, bool, error) {
	definition := SettingDefinition{Key: plugin + "." + item.Key, Plugin: plugin, Label: item.Label, Description: item.Description,
		Default: item.Default}
	if item.Category != "" {
		if item.Component != "Select" {
			return SettingDefinition{}, true, fmt.Errorf("plugin %s: setting %s: a category belongs to a Select, not to %s", plugin, item.Key, item.Component)
		}
		definition.Type, definition.Category = "plugin", item.Category
		return definition, true, nil
	}
	switch item.Component {
	case "Toggle":
		definition.Type = "boolean"
	case "Segmented", "Select":
		definition.Type = "enum"
		for _, value := range item.Values {
			definition.Values = append(definition.Values, value.Value)
		}
	case "Number", "Slider":
		definition.Type, definition.Minimum, definition.Maximum = "integer", item.Min, item.Max
	case "Text":
		if item.Kind == "address" {
			definition.Type = "address"
		} else {
			definition.Type, definition.MaxLength = "string", item.MaxLength
		}
	default:
		return SettingDefinition{}, true, fmt.Errorf("plugin %s: setting %s: component %s holds no setting", plugin, item.Key, item.Component)
	}
	return definition, true, nil
}

// checkDrawn returns the error of the first item of the page whose component the settings tab of mygo does not draw yet. The error names the
// plugin, the page, the item (its position among the items of the page) and the component.
func checkDrawn(plugin string, page DeclaredPage) error {
	position := 0
	for _, section := range page.Sections {
		for _, item := range section.Items {
			if slices.Contains(declaredPendingComponents, item.Component) {
				return fmt.Errorf("settings: plugin %s page %s item %d: component %s is not drawn on mygo", plugin, page.ID, position, item.Component)
			}
			position++
		}
	}
	return nil
}
