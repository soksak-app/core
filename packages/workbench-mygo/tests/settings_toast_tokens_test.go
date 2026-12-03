package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// settingsToastNode is the status element of the undo toast of the settings tab, which carries the text as its label.
func settingsToastNode(f *shellFixture, text string) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Role == ui.RoleStatus && node.Label == text {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// TestTheSettingsToastIsTheDesignToastTokens: the undo toast of the settings tab is the design's .c-toast, with the background bg4, the
// border line2 and the gap of 8px between its text and its button (docs/design/settings-projects-plugins.html, .c-toast).
func TestTheSettingsToastIsTheDesignToastTokens(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.settings.open", nil)
	f.run("core.settings.change", map[string]any{"key": "gap", "value": 20, "scope": "common"})
	f.settle()
	const text = "통로: 12 → 20"
	toast, ok := settingsToastNode(f, text)
	if !ok {
		t.Fatalf("the toast is not drawn; texts %q", f.tester.Texts())
	}
	bg4 := themeToken(t, "midnight", "dark", "bg4")
	line2 := themeToken(t, "midnight", "dark", "line2")
	b := toast.Bounds
	if got := f.pixelOf(b.X+2, b.Y+b.H/2); got != bg4 {
		t.Fatalf("the toast background at its start is %v; want bg4 %v", got, bg4)
	}
	if got := f.pixelOf(b.X+b.W/2, b.Y+0.5); got != line2 {
		t.Fatalf("the toast border at its top is %v; want line2 %v", got, line2)
	}
	label, ok := childNode(toast, text, false)
	if !ok {
		t.Fatalf("the toast text is not inside the toast; texts %q", f.tester.Texts())
	}
	button, ok := childNode(toast, "되돌리기", true)
	if !ok {
		t.Fatalf("the undo button is not inside the toast; texts %q", f.tester.Texts())
	}
	if gap := button.Bounds.X - (label.Bounds.X + label.Bounds.W); gap != 8 {
		t.Fatalf("the gap between the toast text and the undo button is %v; want 8", gap)
	}
}

// childNode finds the first node below the toast with the label, which is a button when button is set.
func childNode(toast ui.ElementNode, label string, button bool) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if !ok && node.Label == label && (node.Role == ui.RoleButton) == button {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(toast.Children)
	return found, ok
}
