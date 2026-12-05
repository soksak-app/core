package workbench

import (
	"testing"
)

// The frame of a content card is the design .card: the fill of the card, the border of the width of a card and the radius of a card,
// with the border color of the focus or of the edge (docs/design/settings-projects-plugins.html, docs/spec/example-model.md#example-model). The look is read from the
// declared component cardFrameLook, which cardFrame applies to the element of the card.
func TestTheCardFrameLookIsTheDesignCardOfItsFocusedAndPlainBorder(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	cases := []struct {
		name   string
		border string
	}{
		{"focused", "focus"},
		{"plain", "edge"},
	}
	for _, tc := range cases {
		want := palette.Edge
		if tc.border == "focus" {
			want = palette.Focus
		}
		look := cardFrameLook(palette, want)
		if look.fill != palette.Card {
			t.Fatalf("%s: the card fill is %v, want the card token %v", tc.name, look.fill, palette.Card)
		}
		if look.border != want {
			t.Fatalf("%s: the border color is %v, want %v", tc.name, look.border, want)
		}
		if look.borderWidth != palette.CardBorder() {
			t.Fatalf("%s: the border width is %v, want %v", tc.name, look.borderWidth, palette.CardBorder())
		}
		if look.radius != palette.CardRadius() {
			t.Fatalf("%s: the radius is %v, want %v", tc.name, look.radius, palette.CardRadius())
		}
	}
}
