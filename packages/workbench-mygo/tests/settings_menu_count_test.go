package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// countIn returns the text of the plain count inside the menu item node: a text of digits only.
func countIn(node ui.ElementNode) (ui.ElementNode, bool) {
	for _, child := range node.Children {
		if child.Role == ui.RoleText && child.Text != "" && len(child.Children) == 0 {
			digits := true
			for _, r := range child.Text {
				digits = digits && r >= '0' && r <= '9'
			}
			if digits {
				return child, true
			}
		}
		if got, ok := countIn(child); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// The plain count at the end of the menu item Explore is the text settingsMenuCount of docs/spec/components/settings.json at
// set-text-help (11.5), the description text of the design (.c-desc), in muted (docs/spec/settings.md#menu, F1987-7.33).
func TestThePlainCountOfAMenuItemIsSettingsMenuCountAtSetTextHelp(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	count, ok := countIn(exposedNodeOf(f, "core.settings-tab.nav", "nav:browse"))
	if !ok {
		t.Fatalf("the menu item 둘러보기 has no count")
	}
	if count.FontSize != 11.5 {
		t.Errorf("the count is %v points, want set-text-help 11.5", count.FontSize)
	}
}
