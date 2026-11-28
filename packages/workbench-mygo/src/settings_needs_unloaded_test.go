package workbench

import (
	"reflect"
	"testing"
)

// The Needs badge of a plugin row names the dependencies that no installed plugin names, also for a plugin that is not loaded: the
// row publishes them in Needs (docs/spec/settings.md#plugin-page, the badge <id> Needs).
func TestTheMissingDependenciesOfAnUnloadedPluginAreTheNeedsOfItsRow(t *testing.T) {
	s := &Shell{}
	rows := []PluginRow{{ID: "demo", State: "requires", Dependencies: []string{"alpha"}, Needs: []string{"alpha"}}}
	if got, want := s.missingDependencies(rows[0]), []string{"alpha"}; !reflect.DeepEqual(got, want) {
		t.Fatalf("missing dependencies %v, want %v (the Needs of the row)", got, want)
	}
}
