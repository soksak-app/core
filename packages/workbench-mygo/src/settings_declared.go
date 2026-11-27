package workbench

import "fmt"

// DeclaredPage is a settings page of a declaration: its sections in order, each with its items, and each item names a component of the
// component set (docs/spec/settings.md#declarations).
type DeclaredPage struct {
	ID       string
	Label    string
	Sections []DeclaredSection
}

// DeclaredSection is a section of a declared page: its label and its items in order.
type DeclaredSection struct {
	ID    string
	Label string
	Items []DeclaredItem
}

// DeclaredItem is one item of a declared section: the component that draws it, its label and the setting key that it changes. A
// Search item also names the command that runs for each change, its placeholder, and the command of its shortcut.
type DeclaredItem struct {
	Component   string
	Label       string
	Key         string
	Command     string
	Placeholder string
	Shortcut    string
}

// declaredComponents maps each component of the set to the exposed element that it draws (docs/spec/settings.md#controls).
var declaredComponents = map[string]string{
	"Toggle":    "core.settings-tab.set",
	"Segmented": "core.settings-tab.choice",
	"Select":    "core.settings-tab.choice",
	"Search":    "core.settings-tab.find",
}

// declaredItemPlan is an item lowered to the exposed element and the setting key of its component.
type declaredItemPlan struct {
	label       string
	key         string
	exposure    string
	command     string
	placeholder string
	shortcut    string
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
			if !ok {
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
				command: item.Command, placeholder: item.Placeholder, shortcut: item.Shortcut})
		}
		plan = append(plan, lowered)
	}
	return plan, nil
}
