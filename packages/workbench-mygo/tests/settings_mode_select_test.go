package workbench_test

import (
	"slices"
	"testing"
)

// TestTheModeOfTheLookPageIsASelectBox checks that the mode of the look page is drawn as a select box of its three values, dark, light and
// system, as the design draws it, and not as a segment (docs/spec/settings.md#controls).
func TestTheModeOfTheLookPageIsASelectBox(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	var choice []string
	for _, control := range f.modal().Controls {
		if control.Key == nil || *control.Key != "mode" {
			continue
		}
		if control.Name == "core.settings-tab.segmented" {
			t.Fatalf("the mode of the look page is drawn as a segment; want a select box")
		}
		if control.Name == "core.settings-tab.choice" && control.Options != nil {
			choice = control.Options
		}
	}
	if want := []string{"dark", "light", "system"}; !slices.Equal(choice, want) {
		t.Fatalf("the select box of the mode offers %q, want %q", choice, want)
	}
}
