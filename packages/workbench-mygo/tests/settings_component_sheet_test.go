package workbench_test

import (
	"encoding/json"
	"os"
	"testing"
)

// The mygo settings tab draws the page of the component sheet fixture from its declaration: the label of each item in the declared
// order, which is the order of the design sheet, the element of each component that has one beside its label, or under it for a wide
// component (Theme, Order, Status, Chip), and no error (docs/spec/settings.md#rows).
// contract: settings.form-components-by-the-shared-sheet
func TestThePageOfTheComponentSheetDrawsEachComponentInTheOrderOfTheSheet(t *testing.T) {
	manifest, err := os.ReadFile("../../../docs/spec/cases/component-sheet/plugin.json")
	if err != nil {
		t.Fatal(err)
	}
	var declared struct {
		Settings []struct {
			Sections []struct {
				Items []struct{ Component, Label string }
			}
		}
	}
	if err := json.Unmarshal(manifest, &declared); err != nil {
		t.Fatal(err)
	}
	sheetText, err := os.ReadFile("../../../docs/spec/cases/form-components-sheet.json")
	if err != nil {
		t.Fatal(err)
	}
	var sheet struct{ Components []struct{ Name string } }
	if err := json.Unmarshal(sheetText, &sheet); err != nil {
		t.Fatal(err)
	}
	stored := &storedHost{installed: `{"plugins":[{"id":"componentsheet","package":"@sok-check/component-sheet","version":"0.0.1",` +
		`"folder":"/installed/plugin","manifest":` + string(manifest) + `}]}`}
	f := startedShell(t, stored)
	f.runQuiet("core.settings.open", nil)
	f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "componentsheet"})
	f.settle()
	items := declared.Settings[0].Sections[0].Items
	if len(items) != len(sheet.Components) {
		t.Fatalf("the fixture declares %d items and the sheet has %d rows", len(items), len(sheet.Components))
	}
	// The components whose row is wide: the label stands over the control, which takes the whole row.
	wide := map[string]bool{"Theme": true, "Order": true, "Status": true, "Chip": true}
	// The element of each component that draws one, by its element name and item.
	elements := map[string][2]string{
		"Button":    {"core.settings-tab.button", ""},
		"Toggle":    {"core.settings-tab.set", "componentsheet.toggle"},
		"Segmented": {"core.settings-tab.segmented", "componentsheet.mode"},
		"Select":    {"core.settings-tab.choice", "componentsheet.open"},
		"Text":      {"core.settings-tab.text", "componentsheet.home"},
		"Number":    {"core.settings-tab.number-value", "componentsheet.close"},
		"Slider":    {"core.settings-tab.set", "componentsheet.gutter"},
		"Search":    {"core.settings-tab.item-search", "componentsheet.search"},
		"Chip":      {"core.settings-tab.value-chip", "dom"},
		"Order":     {"core.settings-tab.order", "order:componentsheet.order:0:up"},
		"Theme":     {"core.settings-tab.theme", "theme:midnight"},
	}
	tree := f.tester.ElementTree()
	previous := float32(-1)
	for index, item := range items {
		if item.Component != sheet.Components[index].Name {
			t.Fatalf("item %d is a %s and row %d of the sheet is %s", index, item.Component, index, sheet.Components[index].Name)
		}
		label, ok := nodeLabeled(tree, item.Label)
		if !ok {
			t.Errorf("the page shows no label %q of the %s row", item.Label, item.Component)
			continue
		}
		if label.Bounds.Y <= previous {
			t.Errorf("the label %q of the %s row stands at %v, not below the row before it at %v", item.Label, item.Component, label.Bounds.Y, previous)
		}
		previous = label.Bounds.Y
		element, ok := elements[item.Component]
		if !ok {
			continue
		}
		node, found := exposedNode(tree, element[0], element[1])
		if !found {
			t.Errorf("the %s row draws no element %s %q", item.Component, element[0], element[1])
			continue
		}
		under := node.Bounds.Y >= label.Bounds.Y+label.Bounds.H
		if under != wide[item.Component] {
			t.Errorf("the %s element at %+v stands under its label at %+v: %v, want %v", item.Component, node.Bounds, label.Bounds, under, wide[item.Component])
		}
	}
	if errors := status[struct {
		Errors []any `json:"errors"`
	}](t, f, "core.settings-tab").Errors; len(errors) != 0 {
		t.Fatalf("the page shows the errors %v", errors)
	}
}
