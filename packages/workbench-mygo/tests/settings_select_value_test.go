package workbench_test

import (
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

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

// The select box is .set-select of the web tab and .c-select of the design: the value starts set-input-pad (10) inside the border and
// ends a gap of space-2 (8) before the chevron icon settings-down of set-menu-icon (16), which ends space-2 (8) inside the border.
func TestTheSelectBoxHoldsItsValueAndTheChevronIconWithTheDesignInsets(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	var box, value ui.ElementNode
	var walk func(nodes []ui.ElementNode) bool
	walk = func(nodes []ui.ElementNode) bool {
		for _, node := range nodes {
			for _, child := range node.Children {
				if child.Role == ui.RoleText && child.Text == "시스템 고정폭" {
					box, value = node, child
					return true
				}
			}
			if walk(node.Children) {
				return true
			}
		}
		return false
	}
	if !walk(f.tester.ElementTree()) {
		t.Fatal("the font select holds no value 시스템 고정폭")
	}
	bw := f.palette().BorderWidth
	if got := value.Bounds.X - box.Bounds.X; got != bw+10 {
		t.Errorf("the value starts %v inside the box, want the border and set-input-pad, %v", got, bw+10)
	}
	if got := box.Bounds.X + box.Bounds.W - (value.Bounds.X + value.Bounds.W); got != bw+8+16+8 {
		t.Errorf("the value ends %v before the end of the box, want the gap, the chevron and the inset, %v", got, bw+8+16+8)
	}
	if strings.Contains(strings.Join(f.tester.Texts(), " "), "▾") {
		t.Errorf("the select draws the chevron as the text ▾, want the icon settings-down")
	}
}
