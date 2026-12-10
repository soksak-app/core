package workbench_test

import (
	"math"
	"testing"
)

// The search field of the project home is the design's .ln-search drawn from the spec (docs/design/settings-projects-plugins.html,
// F1987-7.88): the box core.home.search-box is 46 points high (home-search-h), and the text of the shortcut ⌘O (Ctrl+O on Linux and
// Windows) ends 17 inside its end: the key box stands 12 from the outer end of the search (.ln-search .c-kbd, right 12), and its edge
// and the padding u-2 (4) of its text take 5 more. The box gives the key box the end padding home-search-pad-end (11) inside its own
// edge, as the spec homeSearchBox declares (docs/spec/components/home.json).
func TestTheHomeSearchFieldHasTheDesignBox(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	field := f.box("core.home.search-box", "")
	if math.Abs(float64(field.H)-46) > 0.5 {
		t.Fatalf("the search box is %v high, want the design height 46", field.H)
	}
	text := platformKey("⌘O", "Ctrl+O")
	key, ok := f.tester.Find(text)
	if !ok {
		t.Fatalf("the home draws no shortcut %s", text)
	}
	if end := field.X + field.W - (key.X + key.W); math.Abs(float64(end)-17) > 0.5 {
		t.Fatalf("the shortcut %s ends %v before the end of the search box, want 17 inside it", text, end)
	}
}
