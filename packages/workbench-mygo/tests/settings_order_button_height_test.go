package workbench_test

import "testing"

// The order buttons of a sidebar list are 20 points square (.ob-i .c-btn in the settings design).
func TestTheOrderButtonsOfASidebarListAre20PointsHigh(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.order", "order:sidebarOrder:1:up")
	if !ok {
		t.Fatalf("no up button of the second row; the texts are %q", f.tester.Texts())
	}
	if want := float32(20); node.Bounds.H != want {
		t.Fatalf("the up button of the second row is %v points high, want %v", node.Bounds.H, want)
	}
}
