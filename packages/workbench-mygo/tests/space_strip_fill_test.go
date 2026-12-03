package workbench_test

import "testing"

// The space tab row takes the bg1 token as its background, as the design .ptabs does (docs/design/settings-projects-plugins.html).
func TestTheSpaceTabRowTakesTheBg1Token(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	project := f.host.projects[0]
	active := project["activeSpaceId"].(string)
	node, ok := exposedNode(f.tester.ElementTree(), "core.space-tab", active)
	if !ok {
		t.Fatal("no element core.space-tab of the active space")
	}
	palette := f.palette()
	// The point left of the first tab is inside the padding of the row, so its pixel is the fill of the row.
	if p, want := f.pixelOf(node.Bounds.X-2, node.Bounds.Y+node.Bounds.H/2), palette.Bg1; !sameAs(p, want) {
		t.Fatalf("the space tab row is %v, want bg1 %v", p, want)
	}
}
