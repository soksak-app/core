package workbench_test

import (
	"math"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// TestTheNewSetButtonDrawsThePlusIconBeforeItsLabel checks that the button core.settings-tab.create draws the declared plus icon before its label: the label
// starts after the button padding, the icon of the set menu size and the gap of the button. The icon is decoration, so the element tree
// holds no node for it and the offset of the label is the measure (docs/spec/settings.md#sidebar-sets).
func TestTheNewSetButtonDrawsThePlusIconBeforeItsLabel(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	button := exposedNodeOf(f, "core.settings-tab.create", "")
	label, ok := f.tester.Find("새 세트")
	if !ok {
		t.Fatal("the button 새 세트 draws no label")
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padding := float32(declared.ChromeNumber("space-3", "px"))
	icon := float32(declared.ChromeNumber("set-menu-icon", "px"))
	gap := float32(declared.ChromeNumber("set-btn-gap", "px"))
	want := padding + icon + gap
	// The frame places the label one point after the sum of the three parts, so the check allows 1.5 points.
	if got := label.X - button.Bounds.X; math.Abs(float64(got-want)) > 1.5 {
		t.Fatalf("the label of 새 세트 starts %v points inside the button, want %v: the padding %v, the plus icon %v and its gap %v", got, want, padding, icon, gap)
	}
}
