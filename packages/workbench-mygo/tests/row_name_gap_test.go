package workbench_test

import "testing"

// The open badge of a row starts 6 points after the name, the design's .ln-name gap home-name-gap. The badge's glyph has a left
// side bearing of 1.14 points at this font, so the measured distance from the name's ink is 7.14 points.
func TestTheRowNameIsSixPointsFromItsOpenBadge(t *testing.T) {
	f, _, second := homeOfTwoProjects(t)
	_, _, x1, _ := rowNameInk(t, f, second)
	badge, ok := f.tester.Find("열림")
	if !ok {
		t.Fatalf("the open project shows no badge")
	}
	if got := badge.X - x1; got < 6.64 || got > 7.64 {
		t.Fatalf("the open badge starts %.2f after the name, want 7.14 (gap 6 and the badge side bearing 1.14)", got)
	}
}
