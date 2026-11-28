package workbench_test

import "testing"

// The ↑ and ↓ buttons of a sidebar list are small ghost Buttons, 24 points high (size sm, docs/spec/settings.md#order-rows).
func TestTheOrderButtonsOfASidebarListAreSmallButtons(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.order", "order:sidebarOrder:1:up")
	if !ok {
		t.Fatalf("no up button of the second row; the texts are %q", f.tester.Texts())
	}
	if want := float32(24); node.Bounds.H != want {
		t.Fatalf("the up button of the second row is %v points high, want %v (small)", node.Bounds.H, want)
	}
}
