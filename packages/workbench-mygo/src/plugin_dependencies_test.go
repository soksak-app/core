package workbench

import (
	"encoding/json"
	"reflect"
	"testing"
)

// The row of a plugin publishes the plugin ids of the dependencies of the registry version that installation selects, in id order,
// and null without such a version. The plugins map of a version names each dependency by its package, and the row names it by the id
// of the plugin of the index with that package (docs/spec/installation.md#plugin-operations-in-the-application).
// contract: plugins.status.dependencies-are-the-selected-version-plugins-in-id-order
func TestThePluginRowPublishesTheDependenciesOfTheSelectedVersionInIDOrder(t *testing.T) {
	var state PluginsState
	raw := `{"core":"1.0.0","index":{"plugins":[{"id":"alpha","package":"@acme/plugin-alpha","name":"Alpha","description":"d","license":"MIT","repository":"https://example.test/alpha","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{}}]},{"id":"demo","package":"demo-pkg","name":"Demo","description":"d","license":"MIT","repository":"https://example.test/demo","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{"@acme/plugin-zeta":"^1.0.0","@acme/plugin-alpha":"^1.0.0"}}]},{"id":"zeta","package":"@acme/plugin-zeta","name":"Zeta","description":"d","license":"MIT","repository":"https://example.test/zeta","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{}}]}]},"installed":{"format":3,"plugins":{},"sidecars":{}}}`
	if err := json.Unmarshal([]byte(raw), &state); err != nil {
		t.Fatal(err)
	}
	rows, err := pluginRows(nil, &state, map[string]bool{}, map[string]string{})
	if err != nil {
		t.Fatal(err)
	}
	var demo PluginRow
	for _, row := range rows {
		if row.ID == "demo" {
			demo = row
		}
	}
	if want := []string{"alpha", "zeta"}; !reflect.DeepEqual(demo.Dependencies, want) {
		t.Fatalf("dependencies %v, want %v", demo.Dependencies, want)
	}
}

// The row lists in Needs the dependencies that no installed entry names, in id order, and nil without a selected version
// (docs/spec/installation.md#plugin-operations-in-the-application).
// contract: plugins.status.needs-are-the-dependencies-no-installed-plugin-names
func TestThePluginRowListsTheDependenciesThatNoInstalledPluginNames(t *testing.T) {
	var state PluginsState
	raw := `{"core":"1.0.0","index":{"plugins":[{"id":"alpha","package":"@acme/plugin-alpha","name":"Alpha","description":"d","license":"MIT","repository":"https://example.test/alpha","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{}}]},{"id":"demo","package":"demo-pkg","name":"Demo","description":"d","license":"MIT","repository":"https://example.test/demo","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{"@acme/plugin-zeta":"^1.0.0","@acme/plugin-alpha":"^1.0.0"}}]},{"id":"zeta","package":"@acme/plugin-zeta","name":"Zeta","description":"d","license":"MIT","repository":"https://example.test/zeta","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{}}]}]},"installed":{"format":3,"plugins":{"zeta":{"version":"1.0.0","enabled":true,"sidecars":{}}},"sidecars":{}}}`
	if err := json.Unmarshal([]byte(raw), &state); err != nil {
		t.Fatal(err)
	}
	rows, err := pluginRows(nil, &state, map[string]bool{}, map[string]string{})
	if err != nil {
		t.Fatal(err)
	}
	var demo PluginRow
	for _, row := range rows {
		if row.ID == "demo" {
			demo = row
		}
	}
	if want := []string{"alpha"}; !reflect.DeepEqual(demo.Needs, want) {
		t.Fatalf("needs %v, want %v", demo.Needs, want)
	}
}
