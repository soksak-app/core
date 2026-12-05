package workbench_test

import (
	"math"
	"testing"
)

// A row of the project home is the design's .ln-row (docs/design/settings-projects-plugins.html): the padding 7 8 7 12 (home-row-pad-y, space-2, space-3)
// and at least 48 points high (home-row-min-h), with the meta lines unwrapped (.ln-meta, white-space:nowrap).
func TestAHomeRowHasTheDesignBox(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	tree := f.tester.ElementTree()
	row, ok := groupLabeled(tree, "beta")
	if !ok {
		t.Fatalf("the home draws no row of the project beta")
	}
	// The open row of beta holds the badge Open (20 points) over the path, which is taller than the 48 minimum less the padding, so its
	// height is the content and the padding 7 above and below.
	if row.Bounds.H < 48 {
		t.Fatalf("the row of beta is %v high, want at least the design minimum 48", row.Bounds.H)
	}
	badge, ok := f.tester.Find("열림")
	if !ok {
		t.Fatalf("the open row of beta draws no badge 열림")
	}
	if top := badge.Y - row.Bounds.Y; math.Abs(float64(top)-7) > 0.5 {
		t.Fatalf("the name line of beta starts %v below the row top, want the top padding 7", top)
	}
	path, ok := f.tester.Find("/work/beta")
	if !ok {
		t.Fatalf("the row of beta draws no path")
	}
	if bottom := row.Bounds.Y + row.Bounds.H - (path.Y + path.H); math.Abs(float64(bottom)-7) > 0.5 {
		t.Fatalf("the path of beta ends %v above the row bottom, want the bottom padding 7", bottom)
	}
	mark, ok := f.tester.Find("B")
	if !ok {
		t.Fatalf("the row of beta draws no mark B")
	}
	// The letter is centred in the 28 point mark, so its centre is the left padding 12 and half the mark after the row start.
	if centre := mark.X + mark.W/2 - row.Bounds.X; math.Abs(float64(centre)-26) > 0.5 {
		t.Fatalf("the mark letter of beta is centred %v after the row start, want 26: the left padding 12 and half the mark 28", centre)
	}
}
