package workbench_test

import "testing"

// The reset button of a sidebar list in the project scope is a small Button (.c-btn.sm), 24 points high, as the design's sideGridC
// and its row reset draw it with size sm (docs/spec/settings.md#controls).
func TestTheResetButtonOfTheWorkspaceListIsASmallButton(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings.change", map[string]any{"key": "top", "value": false, "scope": "project"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sidebarOrder": []any{"top", "left", "right", "bottom"}}, "scope": "project"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.reset", "reset:top,sidebarOrder")
	if !ok {
		t.Fatalf("no reset button of the sidebar order; the texts are %q", f.tester.Texts())
	}
	if want := float32(24); node.Bounds.H != want {
		t.Fatalf("the reset button of the sidebar order is %v points high, want %v (a small Button)", node.Bounds.H, want)
	}
	row, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.reset", "reset:top")
	if !ok {
		t.Fatalf("no reset button of the side top; the texts are %q", f.tester.Texts())
	}
	if want := float32(24); row.Bounds.H != want {
		t.Fatalf("the reset button of the side top is %v points high, want %v (a small Button)", row.Bounds.H, want)
	}
}
