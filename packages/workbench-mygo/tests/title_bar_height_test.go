// The title bar row is the design height of 38 points: the title bar of the design, .tb, holds the tools and the tabs of the bar.
package workbench_test

import "testing"

// The title bar row is 38 points high, as the design draws it.
func TestTheTitleBarRowIsThirtyEightPointsHigh(t *testing.T) {
	f := projectWithPlugins(t)
	box := f.box("core.chrome.bar", "")
	if box.H != 38 {
		t.Fatalf("the title bar row is %v points high, want the design height 38", box.H)
	}
}

// The window starts with the title bar row that the declaration gives the first draw, so the first placement of a start already
// carries the surfaces: a placement with no surfaces that only sets the row would tear the surfaces down for a frame.
func TestTheFirstPlacementOfAStartCarriesTheSurfaces(t *testing.T) {
	_, stored := surfaceShell(t)
	if len(stored.requests) != 1 {
		t.Fatalf("the start sent %d placements, want 1", len(stored.requests))
	}
	if surfaces, _ := stored.requests[0]["surfaces"].([]any); len(surfaces) == 0 {
		t.Fatal("the first placement of the start carries no surfaces")
	}
}
