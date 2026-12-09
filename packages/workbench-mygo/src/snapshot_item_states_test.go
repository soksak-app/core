package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	"github.com/egoist/mygo/ui"
)

// An item carries the level of a heading, whether a radio is checked and whether a button holds its list open, as the element tree
// reports them, and leaves out each state that the element does not state, by the shared cases of
// docs/spec/cases/snapshot-item-states.json, which the page and gpuikit read too (docs/spec/exposure.md#window-snapshot).
// contract: snapshot.item-states-by-the-shared-cases
func TestASnapshotItemCarriesTheStatesOfItsElementByTheSharedCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "snapshot-item-states.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name    string `json:"name"`
			Element struct {
				Role     string `json:"role"`
				Level    int    `json:"level"`
				Checked  *bool  `json:"checked"`
				Expanded *bool  `json:"expanded"`
			} `json:"element"`
			Item map[string]any `json:"item"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	registry := NewRegistry(declared)
	roles := map[string]ui.Role{"heading": ui.RoleHeading, "radio": ui.RoleRadio, "button": ui.RoleButton, "paragraph": ui.RoleParagraph}
	for _, c := range file.Cases {
		node := ui.ElementNode{Role: roles[c.Element.Role], Text: c.Name, Bounds: ui.Rect{X: 1, Y: 2, W: 30, H: 10},
			Level: c.Element.Level, Checked: c.Element.Checked, Expanded: c.Element.Expanded}
		item, err := registry.snapshotItem("core.card.tab", 0, node)
		if err != nil {
			t.Fatal(err)
		}
		picked := map[string]any{}
		for _, key := range []string{"level", "checked", "expanded"} {
			if value, ok := item[key]; ok {
				picked[key] = value
			}
		}
		// The item goes out as JSON, so the states are compared as JSON reads them, where a number is a float64.
		encoded, err := json.Marshal(picked)
		if err != nil {
			t.Fatal(err)
		}
		states := map[string]any{}
		if err := json.Unmarshal(encoded, &states); err != nil {
			t.Fatal(err)
		}
		if item["role"] != c.Element.Role {
			t.Errorf("%s: the item has the role %v, want %s", c.Name, item["role"], c.Element.Role)
		}
		if !reflect.DeepEqual(states, c.Item) {
			t.Errorf("%s: the item carries %v, want %v", c.Name, states, c.Item)
		}
	}
}
