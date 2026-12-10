package workbench

import (
	"testing"
)

// The text of an inactive card tab takes the fg2 token of the design card header (docs/design/settings-projects-plugins.html, .card-h color fg2); the active
// tab keeps the fg token, and a tab under the pointer takes fg.
func TestAnInactiveCardTabDrawsItsTextInFg2(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	shell := &Shell{palette: palette}
	if got, want := shell.cardTabColor(false, false), palette.Fg2; got != want {
		t.Fatalf("the inactive card tab text = %v, want the fg2 token %v", got, want)
	}
	if got, want := shell.cardTabColor(true, false), palette.Fg; got != want {
		t.Fatalf("the active card tab text = %v, want the fg token %v", got, want)
	}
	if got, want := shell.cardTabColor(false, true), palette.Fg; got != want {
		t.Fatalf("the hovered card tab text = %v, want the fg token %v", got, want)
	}
}
