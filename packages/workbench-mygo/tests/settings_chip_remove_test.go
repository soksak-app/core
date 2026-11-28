package workbench_test

import "testing"

// The × of a removable chip is .set-chip__x of the web tab and .c-chip-x of the design: a button of set-chip-x (18) square, and the chip
// ends set-chip-rm-pad (3) after it inside its border (docs/spec/settings.md#controls).
func TestTheRemoveButtonOfAChipIsTheDesignSquareAtTheChipEnd(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Chip","label":"칩","values":[{"value":"dom","label":"DOM"}],"command":"core.settings.open","remove":true}`)
	f.settle()
	chip, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.value-chip", "dom")
	if !ok {
		t.Fatalf("no chip dom: %q", f.tester.Texts())
	}
	x, ok := labeledNode(chip.Children, "DOM 빼기")
	if !ok {
		t.Fatal("the chip dom holds no button DOM 빼기")
	}
	if x.Bounds.W != 18 || x.Bounds.H != 18 {
		t.Errorf("the × is %v by %v, want set-chip-x, 18 by 18", x.Bounds.W, x.Bounds.H)
	}
	bw := f.palette().BorderWidth
	if got := chip.Bounds.X + chip.Bounds.W - (x.Bounds.X + x.Bounds.W); got != bw+3 {
		t.Errorf("the chip ends %v after its ×, want the border and set-chip-rm-pad, %v", got, bw+3)
	}
}
