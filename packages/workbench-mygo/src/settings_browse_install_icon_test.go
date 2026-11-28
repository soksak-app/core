package workbench

import "testing"

// The button Install of a Browse row draws the plus icon settings-plus, as the web row and the design's install button do
// (docs/spec/settings.md#browse).
func TestTheInstallButtonOfABrowseRowDrawsThePlusIcon(t *testing.T) {
	model := browseModel(t, 1, func(map[string]any) {})
	found := false
	for _, control := range model.controls {
		if control.Name != "core.settings-tab.plugins.action" || control.Label != "설치" {
			continue
		}
		found = true
		if control.Icon != "settings-plus" {
			t.Fatalf("the button 설치 of a row draws the icon %q, want settings-plus", control.Icon)
		}
	}
	if !found {
		t.Fatalf("the page Browse draws no button 설치")
	}
}
