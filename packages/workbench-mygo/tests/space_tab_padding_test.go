package workbench_test

import "testing"

// The space tab pads its sides by 10 points, as the design .ptab padding does (docs/design/settings-projects-plugins.html, .ptab{padding:0 10px}).
// The close control of a space tab stands at the padding from the right edge of the tab.
func TestTheSpaceTabPadsItsSidesAsTheDesign(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	id := f.host.projects[0]["spaces"].([]any)[0].(map[string]any)["id"].(string)
	tab := f.box("core.space-tab", id)
	closing := f.box("core.space-tab.close", id)
	if got := tab.X + tab.W - (closing.X + closing.W); got != 10 {
		t.Fatalf("the close control of the space tab stands %v points from its right edge, want the design padding 10", got)
	}
}
