package workbench_test

import (
	"testing"
)

// The page title of a settings page is the title of .set-head__title in the design: 16 points at weight 650 (set-head-title).
func TestTheSettingsPageTitleHasTheDesignSizeAndWeight(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	title, ok := nodeWithTextAt(f.tester.ElementTree(), "모양")
	if !ok {
		t.Fatal("the head holds no title 모양")
	}
	if title.FontSize != 16 {
		t.Fatalf("the page title is %v points, the design gives 16", title.FontSize)
	}
	if title.FontWeight != 650 {
		t.Fatalf("the page title has weight %d, the design gives 650", title.FontWeight)
	}
}
