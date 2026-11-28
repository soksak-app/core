package workbench_test

import "testing"

// A Button of the component set is the control height, 28 points (.c-btn with height ctl-h), unless it is small (docs/spec/settings.md#controls).
func TestANormalSettingsButtonIsTheControlHeight(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.create", "sets:create")
	if !ok {
		t.Fatalf("no create button of the sets page; the texts are %q", f.tester.Texts())
	}
	if want := float32(28); node.Bounds.H != want {
		t.Fatalf("the 새 세트 button is %v points high, want %v (the control height)", node.Bounds.H, want)
	}
}
