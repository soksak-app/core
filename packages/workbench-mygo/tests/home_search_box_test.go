package workbench_test

import (
	"math"
	"testing"
)

// The search field of the project home is the design's .ln-search input (docs/design/settings-projects-plugins.html): 46 points high (home-search-h), with the
// search icon inside at 14 from its start and the shortcut ⌘O inside at 12 from its end (home-search-icon-x, home-search-key-end).
func TestTheHomeSearchFieldHasTheDesignBox(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	field, ok := f.tester.Find("프로젝트 찾기")
	if !ok {
		t.Fatalf("the home draws no search field 프로젝트 찾기")
	}
	if math.Abs(float64(field.H)-46) > 0.5 {
		t.Fatalf("the search field is %v high, want the design height 46", field.H)
	}
	key, ok := f.tester.Find("⌘O")
	if !ok {
		t.Fatalf("the home draws no shortcut ⌘O")
	}
	if end := field.X + field.W - (key.X + key.W); math.Abs(float64(end)-12) > 0.5 {
		t.Fatalf("the shortcut ⌘O ends %v before the end of the search field, want 12 inside it", end)
	}
}
