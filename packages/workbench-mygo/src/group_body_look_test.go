package workbench

import (
	"testing"
)

// The body of a group card is the frame of a card with the body color of its level: its fill is the Body of GroupLook and its corner
// radius is the radius of a card (docs/spec/groups.md#drawing). The look is read from the declared component groupBodyLook, which
// groupBody applies to the element of the group card.
func TestTheGroupCardBodyLookIsTheBodyOfItsLevelWithTheCardRadius(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	const level, fade = 2, 0.5
	look := groupBodyLook(palette, level, fade)
	if want := palette.GroupLook(level, fade, false).Body; look.fill != want {
		t.Fatalf("the group body fill is %v, want the body of its level %v", look.fill, want)
	}
	if want := palette.CardRadius(); look.radius != want {
		t.Fatalf("the group body radius is %v, want the card radius %v", look.radius, want)
	}
}
