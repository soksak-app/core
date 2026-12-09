package workbench

import "testing"

// The strip centres its active tab in the width that the layout gave it, which the last frame reports as the width of the content less
// the scroll range, and not in a width that the head computes on its own (docs/spec/example-model.md#card-tabs).
func TestTheStripCentresItsTabInTheWidthThatTheLayoutGaveIt(t *testing.T) {
	// The content is 1000 wide and scrolls 600: the layout gave the strip 400, so a tab at 300 of 100 centres at 350 - 200.
	if got := stripCentre(300, 100, 1000, 600); got != 150 {
		t.Fatalf("the strip of 400 centres the tab at %v, want 150", got)
	}
	// The scroll stops at its range and at its start.
	if got := stripCentre(900, 100, 1000, 600); got != 600 {
		t.Fatalf("the last tab centres at %v, want the end 600", got)
	}
	if got := stripCentre(0, 100, 1000, 600); got != 0 {
		t.Fatalf("the first tab centres at %v, want the start 0", got)
	}
	// A strip whose tabs fit does not scroll.
	if got := stripCentre(300, 100, 500, 0); got != 0 {
		t.Fatalf("a strip that fits scrolls to %v, want 0", got)
	}
}
