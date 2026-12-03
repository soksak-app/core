package workbench

import (
	"testing"
)

// A button of a card head has the radius of a small control, and when the pointer is over it, its fill is the faded Fg of the inset mix
// (the hover of .chrome__act in docs/design/settings-projects-plugins.html, docs/spec/example-model.md#example-model). Without the pointer it has no fill. The look is
// read from the declared component headButtonLook, which headButton applies to the button.
func TestTheCardHeadButtonLookIsTheInsetFadeWhenHoveredAndNoFillAtRest(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	const mix, radius = 0.1, 5
	hovered := headButtonLook(palette, true, mix, radius)
	if !hovered.filled || hovered.fill != faded(palette.Fg, mix) {
		t.Fatalf("the hovered head button fill is %v (filled %v), want the faded Fg %v", hovered.fill, hovered.filled, faded(palette.Fg, mix))
	}
	if hovered.radius != radius {
		t.Fatalf("the head button radius is %v, want %v", hovered.radius, radius)
	}
	rest := headButtonLook(palette, false, mix, radius)
	if rest.filled {
		t.Fatalf("a head button at rest draws a fill %v, want none", rest.fill)
	}
	if rest.radius != radius {
		t.Fatalf("the head button radius at rest is %v, want %v", rest.radius, radius)
	}
}
