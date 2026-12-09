package workbench_test

import "testing"

// The box of the rows of a section is controlsBox of docs/spec/components/controls.json: a group named after its section, in the rule line
// on the card fill (docs/spec/settings.md#rows, F1987-7.35).
func TestTheBoxOfASectionIsTheGroupControlsBox(t *testing.T) {
	f := settingsSection(t, "plugins")
	card, ok := labelNodeOf(f.tester.ElementTree(), "설치된 플러그인 카드")
	if !ok {
		t.Fatal("the plugins page has no box of the section 설치된 플러그인")
	}
	p := f.palette()
	if got := f.pixelOf(card.Bounds.X+0.5, card.Bounds.Y+card.Bounds.H/2); !near(got, opaque(p.Rule)) {
		t.Fatalf("the left edge of the box is %v, want the rule line %v", got, opaque(p.Rule))
	}
	if got := f.pixelOf(card.Bounds.X+card.Bounds.W/2, card.Bounds.Y+4); !near(got, opaque(p.Card)) {
		t.Fatalf("the fill of the box is %v, want the card fill %v", got, opaque(p.Card))
	}
}
