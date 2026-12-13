package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"testing"
)

// TestEachPluginNameOrderCaseSortsItsNames runs each shared case of docs/spec/cases/plugin-name-order.json on the order of two plugin
// names in the pages Installed and Browse (docs/spec/settings.md#plugins).
func TestEachPluginNameOrderCaseSortsItsNames(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "plugin-name-order.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name  string   `json:"name"`
			Order []string `json:"order"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			catalog := []PluginRow{}
			for _, name := range slices.Backward(each.Order) {
				catalog = append(catalog, PluginRow{Name: name})
			}
			sortBrowseCatalog(catalog, "name")
			got := []string{}
			for _, row := range catalog {
				got = append(got, row.Name)
			}
			if !slices.Equal(got, each.Order) {
				t.Errorf("Browse lists %q, want %q", got, each.Order)
			}
		})
	}
}
