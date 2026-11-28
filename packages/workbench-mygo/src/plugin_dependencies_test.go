package workbench

import (
	"encoding/json"
	"reflect"
	"testing"
)

// The row of a plugin publishes the plugin ids of the dependencies of the registry version that installation selects, in id order,
// and null without such a version (docs/spec/installation.md#plugin-operations-in-the-application).
// contract: plugins.status.dependencies-are-the-selected-version-plugins-in-id-order
func TestThePluginRowPublishesTheDependenciesOfTheSelectedVersionInIDOrder(t *testing.T) {
	var state PluginsState
	raw := `{"core":"1.0.0","index":{"plugins":[{"id":"demo","package":"demo-pkg","name":"Demo","description":"d","license":"MIT","repository":"https://example.test/demo","maker":"m","categories":[],"updated":"2026-11-01","versions":[{"version":"1.0.0","engines":{"soksak":">=1.0.0"},"release":{},"sidecars":{},"plugins":{"zeta":"^1.0.0","alpha":"^1.0.0"}}]}]},"installed":{"format":3,"plugins":{},"sidecars":{}}}`
	if err := json.Unmarshal([]byte(raw), &state); err != nil {
		t.Fatal(err)
	}
	rows, err := pluginRows(nil, &state, map[string]bool{}, map[string]string{})
	if err != nil {
		t.Fatal(err)
	}
	if len(rows) != 1 {
		t.Fatalf("rows %d, want 1", len(rows))
	}
	if want := []string{"alpha", "zeta"}; !reflect.DeepEqual(rows[0].Dependencies, want) {
		t.Fatalf("dependencies %v, want %v", rows[0].Dependencies, want)
	}
}
