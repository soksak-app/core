package workbench

import (
	"testing"
)

// The pill of a card tab has the radius of a small control, and its fill is the faded Fg of the chip selection when the tab is on, with
// no fill when it is off (the chip look of .tab in docs/design/settings-projects-plugins.html, docs/spec/example-model.md#example-model). The look is read from the
// declared component tabPillLook, which tabPill applies to the button of the tab.
func TestTheTabPillLookIsTheSelectionFadeWhenOnAndNoFillWhenOff(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	const mix, radius = 0.12, 5
	on := tabPillLook(palette, true, mix, radius)
	if !on.filled || on.fill != faded(palette.Fg, mix) {
		t.Fatalf("the selected tab fill is %v (filled %v), want the faded Fg %v", on.fill, on.filled, faded(palette.Fg, mix))
	}
	if on.radius != radius {
		t.Fatalf("the selected tab radius is %v, want %v", on.radius, radius)
	}
	off := tabPillLook(palette, false, mix, radius)
	if off.filled {
		t.Fatalf("an unselected tab draws a fill %v, want none", off.fill)
	}
	if off.radius != radius {
		t.Fatalf("the unselected tab radius is %v, want %v", off.radius, radius)
	}
}
