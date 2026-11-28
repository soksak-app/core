package workbench_test

import "testing"

// The sets page draws no group title: the design's renderSets has the set rows and the button New set and no title above them, and the
// page head names the page (docs/spec/settings.md#sidebar-sets).
func TestTheSetsPageDrawsNoGroupTitle(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	for _, text := range f.tester.Texts() {
		if text == "세트" {
			t.Fatalf("the sets page draws the group title 세트, texts %q", f.tester.Texts())
		}
	}
	if !f.tester.HasText("새 세트") {
		t.Fatalf("the sets page has no button 새 세트, texts %q", f.tester.Texts())
	}
}
