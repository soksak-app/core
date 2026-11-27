package workbench_test

import (
	"math"
	"testing"
)

// The meta of a row is two lines, the space count and the date, right-aligned in one block (settings-36 11.html, .home-row__meta:
// text-align right, one block below the name line).
func TestTheRowMetaIsTwoRightAlignedLines(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	space, ok := f.tester.Find("스페이스 1")
	if !ok {
		t.Fatalf("the rows show no space count")
	}
	date, ok := f.tester.Find("오늘")
	if !ok {
		t.Fatalf("the rows show no date")
	}
	if date.Y < space.Y+space.H-0.5 {
		t.Fatalf("the date starts at %v, above the end of the space count line at %v: the meta is not two lines", date.Y, space.Y+space.H)
	}
	if right := date.X + date.W - (space.X + space.W); math.Abs(float64(right)) > 0.5 {
		t.Fatalf("the date ends %v from the end of the space count, want 0: the meta is not right-aligned", right)
	}
	// The space count is 11.5 points (settings-36 11.html, .home-row__meta: set-text-help). At 11.5 points it measures 44.36 points
	// wide with this font, and at the caption size of 10 points 39.04 (the Red of this size).
	if math.Abs(float64(space.W)-44.36) > 0.5 {
		t.Fatalf("the space count is %.2f wide, want 44.36 at 11.5 points", space.W)
	}
}
