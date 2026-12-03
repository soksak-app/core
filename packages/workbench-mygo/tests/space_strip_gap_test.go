package workbench_test

import "testing"

// The space strip spaces its tabs by the design gap of 4 points (docs/design/settings-projects-plugins.html, .ptabs{gap:4px}).
func TestTheSpaceStripSpacesItsTabsAsTheDesign(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	spaces := f.host.projects[0]["spaces"].([]any)
	if len(spaces) != 2 {
		t.Fatalf("the project holds %v, want two spaces", spaces)
	}
	first := f.box("core.space-tab", spaces[0].(map[string]any)["id"].(string))
	second := f.box("core.space-tab", spaces[1].(map[string]any)["id"].(string))
	if got := second.X - (first.X + first.W); got != 4 {
		t.Fatalf("the space tabs are %v points apart, want the design gap 4", got)
	}
}
