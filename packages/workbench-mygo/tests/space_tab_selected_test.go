package workbench_test

import "testing"

// The selected space tab takes the acc-soft token over the row bg1, as the design .ptab.on does (docs/design/settings-projects-plugins.html).
func TestTheSelectedSpaceTabTakesTheAccSoftToken(t *testing.T) {
	f := openedShell(t)
	f.click("core.space-tab.add", "")
	active := f.host.projects[0]["activeSpaceId"].(string)
	node, ok := exposedNode(f.tester.ElementTree(), "core.space-tab", active)
	if !ok {
		t.Fatal("no element core.space-tab of the active space")
	}
	palette := f.palette()
	// The left padding of the tab holds no text, so its pixel is the fill of the tab.
	if p, want := f.pixelOf(node.Bounds.X+3, node.Bounds.Y+node.Bounds.H/2), tinted(palette.Bg1, palette.AccSoft); !sameAs(p, want) {
		t.Fatalf("the selected space tab is %v, want acc-soft over the row bg1 %v", p, want)
	}
}
