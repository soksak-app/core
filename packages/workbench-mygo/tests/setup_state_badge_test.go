package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// setupStateBadgeOf returns the badge box of a setup state with the label and its text: a box of 20 points whose child is the label.
func setupStateBadgeOf(ns []ui.ElementNode, label string) (ui.ElementNode, ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Label == label && n.Bounds.H == 20 && n.Bounds.X > 200 {
			for _, child := range n.Children {
				if child.Text == label {
					return n, child, true
				}
			}
		}
		if box, text, ok := setupStateBadgeOf(n.Children, label); ok {
			return box, text, true
		}
	}
	return ui.ElementNode{}, ui.ElementNode{}, false
}

// The state of a setup part is drawn as the badge of the design: the label in 11 points at weight 600 in a box of 20 points, with its text in
// the middle (docs/spec/settings.md#agents). The table covers each state of the agent group.
func TestTheSetupStatesAreDrawnAsBadges(t *testing.T) {
	cases := []struct {
		name   string
		states []setupAnswer
		label  string
	}{
		{"installed part", []setupAnswer{{parts: setupInstalled}}, "설치됨"},
		{"differing part", []setupAnswer{{parts: setupMissing}}, "다름"},
		{"absent part", []setupAnswer{{parts: setupMissing}}, "없음"},
	}
	for _, tc := range cases {
		host := &setupHost{states: tc.states}
		f := setupShell(t, host)
		f.click("core.chrome.settings", "")
		f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
		f.tester.SetSize(1200, 3200)
		f.settle()
		box, text, ok := setupStateBadgeOf(f.tester.ElementTree(), tc.label)
		if !ok {
			t.Errorf("%s: the agent group draws no badge %q", tc.name, tc.label)
			continue
		}
		if text.FontSize != 11 || text.FontWeight != 600 {
			t.Errorf("%s: the badge text is %v points at weight %d, the design gives 11 at 600", tc.name, text.FontSize, text.FontWeight)
		}
		if math.Abs(float64((text.Bounds.Y+text.Bounds.H/2)-(box.Bounds.Y+box.Bounds.H/2))) > 0.5 {
			t.Errorf("%s: the badge text is not in the middle of its box", tc.name)
		}
	}
}
