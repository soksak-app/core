package workbench_test

import (
	"image/color"
	"testing"
)

// The label of an unselected section tab is the fg2 token of the palette, as the design draws .sb-tab (docs/design/settings-projects-plugins.html,
// docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheUnselectedSectionTabLabelIsDrawnInFg2(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	card := f.tabbedCards()[0]
	f.run("core.card.sidebar.set", map[string]string{"card": card, "side": "left", "set": "set-boxprobe"})
	// The selected section is the one of the declaration that the test selects: boxprobe.tabs is selected, boxprobe.history is not.
	f.run("core.sidebar.section.select", map[string]string{"sidebar": card + ":left", "section": "boxprobe.tabs"})
	tab := element(t, f.tester, "core.sidebar.section.tab", card+":left/boxprobe.history")
	want := f.palette().Fg2
	f.tester.SetScale(tokenScale)
	if !f.nodeHasColor(tab, color.RGBA{want.R, want.G, want.B, 255}) {
		t.Fatalf("the unselected tab %q has no pixel of the fg2 token %v", tab.Label, want)
	}
}
