package workbench_test

import "testing"

// The toggle of a setting is a switch of 34 by 20 points, the size of the design's Toggle component (docs/spec/settings.md#controls).
func TestTheToggleOfASettingIsASwitchOf34By20(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	node := exposedNodeOf(f, "core.settings-tab.set", "dim")
	if node.Bounds.W != 34 || node.Bounds.H != 20 {
		t.Fatalf("the toggle of dim is %v by %v points; want 34 by 20", node.Bounds.W, node.Bounds.H)
	}
}
