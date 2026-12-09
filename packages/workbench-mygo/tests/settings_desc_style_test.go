package workbench_test

import (
	"math"
	"testing"
)

// The description under the page title is 12 points, the design's .set-head__desc with set-text-sm.
func TestTheSettingsPageDescriptionHasTheDesignSize(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	description, ok := nodeWithTextAt(f.tester.ElementTree(), "테마와 모드, 카드의 간격·모서리·글꼴.")
	if !ok {
		t.Fatal("the head holds no description")
	}
	if description.FontSize != 12 {
		t.Fatalf("the page description is %v points, the design gives 12", description.FontSize)
	}
}

// The description is drawn in fg2, the color of .c-head p in the design (set-head-desc color: fg2).
func TestTheSettingsPageDescriptionIsTheFg2Token(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	description, ok := nodeWithTextAt(f.tester.ElementTree(), "테마와 모드, 카드의 간격·모서리·글꼴.")
	if !ok {
		t.Fatal("the head holds no description")
	}
	f.tester.SetScale(tokenScale)
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	if tokenPixels(f, description.Bounds, fg2) == 0 {
		t.Fatalf("no pixel of the page description draws fg2 %v", fg2)
	}
}

// The description starts 2 points below the title (set-head-desc-gap): the box of the paragraph settingsPageDescription starts at the bottom of the title
// and holds the gap as its top padding (F1987-7.27).
func TestTheSettingsPageDescriptionFollowsTheTitleByTwoPoints(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	nodes := f.tester.ElementTree()
	title, ok := nodeWithTextAt(nodes, "모양")
	if !ok {
		t.Fatal("the head holds no title 모양")
	}
	description, ok := nodeWithTextAt(nodes, "테마와 모드, 카드의 간격·모서리·글꼴.")
	if !ok {
		t.Fatal("the head holds no description")
	}
	gap := description.Bounds.Y - (title.Bounds.Y + title.Bounds.H)
	if math.Abs(float64(gap)) > 0.5 {
		t.Fatalf("the box of the description starts %v points below the title, want it at the title and the gap as its padding", gap)
	}
	if description.Bounds.H < 2+description.FontSize {
		t.Fatalf("the description box is %v points high, less than the gap 2 and its line of %v points", description.Bounds.H, description.FontSize)
	}
}
