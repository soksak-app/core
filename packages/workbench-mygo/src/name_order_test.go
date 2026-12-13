package workbench

import (
	"encoding/json"
	"os"
	"slices"
	"testing"
)

// The names of a list that is sorted by name stand in the order of the shared cases (docs/spec/settings.md#installed).
// contract: settings.plugins.name-order
func TestThePluginNamesStandInTheOrderOfTheCases(t *testing.T) {
	raw, err := os.ReadFile("../../../docs/spec/cases/name-order.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name   string   `json:"name"`
			Sorted []string `json:"sorted"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(raw, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("name-order.json has no case")
	}
	for _, c := range file.Cases {
		rows := make([]PluginRow, 0, len(c.Sorted))
		for _, name := range slices.Backward(c.Sorted) {
			rows = append(rows, PluginRow{Name: name})
		}
		sortBrowseCatalog(rows, "name")
		var shown []string
		for _, row := range rows {
			shown = append(shown, row.Name)
		}
		if !slices.Equal(shown, c.Sorted) {
			t.Errorf("%s: the rows stand as %q, want %q", c.Name, shown, c.Sorted)
		}
	}
}
