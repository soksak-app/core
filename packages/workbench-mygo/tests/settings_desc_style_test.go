package workbench_test

import (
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
