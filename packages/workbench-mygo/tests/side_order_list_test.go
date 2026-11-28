package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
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

// The rows of a side list stand directly in the card of the section, as the design's .sl in its .c-card: no list box of their own and
// no padding of the card around them. A row is set-side-row-min-h (44) high, so the rows are 44 apart; the separator of each row after
// the first lies inside its height, so the controls of the second row sit half a border lower in it than those of the first. Its number
// starts set-side-pad-start (14) inside the card border, and its side name starts set-side-n (18) plus space-2 (8) after the number
// (docs/spec/settings.md#order-rows).
func TestTheRowsOfASideListStandInTheCardWithTheSideListGeometry(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	group, ok := labelNodeOf(f.tester.ElementTree(), "사이드바")
	if !ok {
		t.Fatalf("the workspace page has no group 사이드바, texts %q", f.tester.Texts())
	}
	card, ok := labelNodeOf(group.Children, "사이드바 카드")
	if !ok {
		t.Fatal("the group 사이드바 holds no card of its rows")
	}
	if _, ok := findRole(card.Children, ui.RoleList, "사이드바 순서"); ok {
		t.Fatal("the card holds a list box of its own, the .c-order of the design, not the side list .sl")
	}
	var selects []ui.Rect
	for _, side := range []string{"left", "right", "top", "bottom"} {
		node, ok := exposedNode(card.Children, "core.settings-tab.link", "link:"+side+":")
		if !ok {
			t.Fatalf("the card has no set select of %s", side)
		}
		selects = append(selects, node.Bounds)
	}
	bw := f.palette().BorderWidth
	for index := 1; index < len(selects); index++ {
		want := float32(44)
		if index == 1 {
			want += bw / 2
		}
		if got := selects[index].Y - selects[index-1].Y; got != want {
			t.Errorf("the select of row %d is %v under the select before it, want %v of set-side-row-min-h (44)", index+1, got, want)
		}
	}
	if want := 4*float32(44) + 2*bw; card.Bounds.H != want {
		t.Errorf("the card of the side list is %v high, want four rows of 44 and its border, %v", card.Bounds.H, want)
	}
	number, ok := textNodeOf(card.Children, "1")
	if !ok {
		t.Fatal("the first row draws no number")
	}
	if got := number.Bounds.X - card.Bounds.X; got != bw+14 {
		t.Errorf("the number starts %v inside the card, want the border %v and set-side-pad-start (14)", got, bw)
	}
	name, ok := textNodeOf(card.Children, "왼쪽")
	if !ok {
		t.Fatal("the first row draws no side name")
	}
	if got := name.Bounds.X - number.Bounds.X; got != 18+8 {
		t.Errorf("the side name starts %v after the number, want set-side-n (18) and space-2 (8)", got)
	}
}

// The buttons ↑ and ↓ of a row stand next to each other with no gap, as the design's .sl-mv and .c-order-btns hold them in a flex row
// with no gap (docs/spec/settings.md#order-rows).
func TestTheOrderButtonsOfARowStandWithNoGap(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	for index := 0; index < 4; index++ {
		up := f.box("core.settings-tab.order", "order:sidebarOrder:"+string(rune('0'+index))+":up")
		down := f.box("core.settings-tab.order", "order:sidebarOrder:"+string(rune('0'+index))+":down")
		if got := down.X - (up.X + up.W); got != 0 {
			t.Errorf("the ↓ of row %d is %v after its ↑, want 0", index+1, got)
		}
	}
}
