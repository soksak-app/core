package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// findRole returns the first node of the role with the label, in document order.
func findRole(nodes []ui.ElementNode, role ui.Role, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Role == role && node.Label == label {
			return node, true
		}
		if found, ok := findRole(node.Children, role, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// The side list of the workspace page is the design's .c-order: rows of set-order-row-h, which follow each other with no gap; the
// 1-point separator of each row after the first lies inside that height (box-sizing border-box), and the list has a 1-point
// border. The list stands in the design card with the padding of set-row-pad-y and set-row-pad-x (docs/spec/settings.md#order-rows).
func TestTheSideListOfTheWorkspaceIsTheDesignOrderList(t *testing.T) {
	f := settingsSection(t, "workspace")
	f.tester.SetSize(1200, 3200)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	rowH, _ := declared.Metric("set-order-row-h")
	padY, _ := declared.Metric("set-row-pad-y")
	padX, _ := declared.Metric("set-row-pad-x")
	_ = padX
	first := f.box("core.settings-tab.order", "order:sidebarOrder:1:up")
	second := f.box("core.settings-tab.order", "order:sidebarOrder:2:up")
	if pitch := second.Y - first.Y; pitch != float32(rowH) {
		t.Fatalf("the rows of the side list are %v apart; want the row height %v, the separator inside it", pitch, rowH)
	}
	tree := f.tester.ElementTree()
	list, ok := findRole(tree, ui.RoleList, "사이드바 순서")
	if !ok {
		t.Fatalf("no side list in the workspace page")
	}
	if want := 4*float32(rowH) + 2; list.Bounds.H != want {
		t.Fatalf("the side list is %v high; want 4 rows of %v and the border, %v", list.Bounds.H, rowH, want)
	}
	card, ok := findRole(tree, ui.RoleGroup, "사이드바 카드")
	if !ok {
		t.Fatalf("no card of the side list in the workspace page")
	}
	if want := list.Bounds.H + 2*float32(padY) + 2; card.Bounds.H != want {
		t.Fatalf("the card of the side list is %v high; want the list %v with padding %v and the border, %v", card.Bounds.H, list.Bounds.H, padY, want)
	}
}
