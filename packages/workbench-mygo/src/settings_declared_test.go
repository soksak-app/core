package workbench

import (
	"strings"
	"testing"
)

// A page declaration lowers to its sections in declaration order, and each item to the exposed element of its component, so the three
// items of two sections draw as three exposed controls in order (docs/spec/settings.md#declarations).
func TestADeclaredPageLowersSectionsAndItemsInOrder(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{
			{Component: "Toggle", Label: "Dim", Key: "dim"},
		}},
		{ID: "two", Label: "Second", Items: []DeclaredItem{
			{Component: "Segmented", Label: "Mode", Key: "mode"},
			{Component: "Select", Label: "Opening", Key: "projectOpening"},
		}},
	}}
	plan, err := planDeclaredPage(page)
	if err != nil {
		t.Fatalf("a valid page is refused: %v", err)
	}
	var labels, names, keys []string
	for _, section := range plan {
		labels = append(labels, section.label)
		for _, item := range section.items {
			names = append(names, item.exposure)
			keys = append(keys, item.key)
		}
	}
	if strings.Join(labels, ",") != "First,Second" {
		t.Fatalf("section labels = %v; want First, Second", labels)
	}
	if strings.Join(names, ",") != "core.settings-tab.set,core.settings-tab.choice,core.settings-tab.choice" {
		t.Fatalf("exposed controls = %v", names)
	}
	if strings.Join(keys, ",") != "dim,mode,projectOpening" {
		t.Fatalf("item keys = %v; want dim, mode, projectOpening", keys)
	}
}

// A component that is not in the component set refuses the page, and the error names the component.
func TestADeclaredPageRefusesAnUnknownComponentByName(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{{Component: "Dropdown", Label: "X", Key: "x"}}},
	}}
	_, err := planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Dropdown") {
		t.Fatalf("an unknown component error = %v; want it to name Dropdown", err)
	}
}

// A Search lowers to the search field exposure with its command, placeholder and shortcut name, and a Search without a command is
// refused with an error that names the component (docs/spec/settings.md#controls).
func TestADeclaredSearchLowersToItsFieldWithItsCommandAndShortcut(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{
			{Component: "Search", Label: "Find", Command: "core.settings-tab.find", Placeholder: "설정 찾기", Shortcut: "core.settings-tab.find.focus"},
		}},
	}}
	plan, err := planDeclaredPage(page)
	if err != nil {
		t.Fatalf("a valid Search is refused: %v", err)
	}
	item := plan[0].items[0]
	if item.exposure != "core.settings-tab.find" || item.command != "core.settings-tab.find" || item.placeholder != "설정 찾기" || item.shortcut != "core.settings-tab.find.focus" {
		t.Fatalf("the Search lowered to %+v", item)
	}
	page.Sections[0].Items[0].Command = ""
	_, err = planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Search") || !strings.Contains(err.Error(), "command") {
		t.Fatalf("a Search without a command error = %v; want it to name Search and command", err)
	}
}

// A Search field on a component that takes none of them is refused by name, so no value of a declaration is dropped.
func TestADeclaredPageRefusesASearchFieldOnAnotherComponent(t *testing.T) {
	page := DeclaredPage{ID: "main", Label: "Main", Sections: []DeclaredSection{
		{ID: "one", Label: "First", Items: []DeclaredItem{{Component: "Toggle", Label: "Dim", Key: "dim", Shortcut: "x"}}},
	}}
	_, err := planDeclaredPage(page)
	if err == nil || !strings.Contains(err.Error(), "Toggle") {
		t.Fatalf("a Toggle with a shortcut error = %v; want it to name Toggle", err)
	}
}
