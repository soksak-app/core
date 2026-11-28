package workbench_test

import "testing"

// The Segmented of the settings head is one row of the field height, 28 points (.set-segmented with height field-h), with its
// segments inside its padding (docs/spec/settings.md#controls).
func TestTheScopeSegmentedIsTheFieldHeight(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.segmented", "scope")
	if !ok {
		t.Fatalf("no scope Segmented; the texts are %q", f.tester.Texts())
	}
	if want := float32(28); node.Bounds.H != want {
		t.Fatalf("the scope Segmented is %v points high, want %v (the field height)", node.Bounds.H, want)
	}
}
