package workbench_test

import "testing"

// The select box of a setting shows the label of its chosen option as the element core.settings-tab.select-value keyed by the setting
// (docs/spec/settings.md#controls).
func TestTheSelectBoxShowsTheLabelOfItsChosenOptionAsItsValueElement(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.select-value", "font")
	if !ok {
		t.Fatalf("the select box of the font has no value element; texts %q", f.tester.Texts())
	}
	if node.Text != "시스템 고정폭" {
		t.Fatalf("the value element of the font shows %q, want the label of the chosen option 시스템 고정폭", node.Text)
	}
}
