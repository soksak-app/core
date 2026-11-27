package workbench_test

import (
	"math"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A row of a section box is its control with the padding above and below, and the edge line between two rows: two adjacent rows with
// a 28 point control stand 2·set-row-pad-y + field-h + the edge apart, as the design's .c-row does (docs/spec/settings.md#rows).
func TestAControlRowIsItsControlWithItsPadding(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padY64, _ := declared.Metric("set-row-pad-y")
	padY := float32(padY64)
	fieldH64, _ := declared.Metric("field-h")
	fieldH := float32(fieldH64)
	edge := float32(f.palette().BorderWidth)
	font := exposedNodeOf(f, "core.settings-tab.choice", "font").Bounds
	size := exposedNodeOf(f, "core.settings-tab.stepper", "size").Bounds
	want := 2*padY + fieldH + edge
	if got := size.Y - font.Y; math.Abs(float64(got-want)) > 0.5 {
		t.Errorf("the row of size starts %v after the row of font; want %v: the padding %v above and below, the control %v and the edge %v", got, want, padY, fieldH, edge)
	}
}
