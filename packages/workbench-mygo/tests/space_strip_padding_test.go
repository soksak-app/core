package workbench_test

import "testing"

// The space strip pads its ends by 8 points, as the design .ptabs padding does (docs/design/settings-projects-plugins.html, .ptabs{padding:4px 8px}).
// Without a project column the strip starts at the left edge of the window, so the first tab starts at the padding.
func TestTheSpaceStripPadsItsEndsAsTheDesign(t *testing.T) {
	f := openedShell(t)
	id := f.host.projects[0]["spaces"].([]any)[0].(map[string]any)["id"].(string)
	first := f.box("core.space-tab", id)
	if first.X != 8 {
		t.Fatalf("the first space tab starts %v points into the window, want the design padding 8", first.X)
	}
}
