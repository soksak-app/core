package workbench_test

import (
	"testing"
)

// The saving note of the foot is 11.5 points, the design's set-text-help (.set-foot). It held this size before the note was tested.
func TestTheSettingsFootTextHasTheDesignSize(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	foot, ok := nodeWithTextAt(f.tester.ElementTree(), "바꾼 값은 바로 저장된다")
	if !ok {
		t.Fatal("the foot holds no saving note")
	}
	if foot.FontSize != 11.5 {
		t.Fatalf("the foot text is %v points, the design gives 11.5", foot.FontSize)
	}
}
