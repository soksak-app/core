package workbench_test

import (
	"math"
	"testing"
)

// The description of a settings page ends 14 points above the pane, the bottom padding of the page head of the design
// (docs/spec/settings.md#page-head).
func TestTheSettingsPageHeadEndsFourteenPointsAboveThePane(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	nodes := f.tester.ElementTree()
	description, ok := firstTextNode(nodes, "테마와 모드, 카드의 간격·모서리·글꼴.")
	if !ok {
		t.Fatal("the look page holds no description")
	}
	pane, ok := exposedNode(nodes, "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("the settings page holds no pane")
	}
	gap := float64(pane.Bounds.Y - (description.Bounds.Y + description.Bounds.H))
	if math.Abs(gap-14) > 0.1 {
		t.Fatalf("the description ends %.2f points above the pane, want 14", gap)
	}
}
