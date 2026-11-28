package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A choice of two values is the Segmented of the design (.set-segmented, packages/workbench/settings.css): the box
// core.settings-tab.segmented of the field height, set-seg-pad inside its border and between its segments, and each segment set-seg-b-pad
// on each side of its label at set-text-sm, the chosen one in the weight 600, and as high as the box inside its padding
// (docs/spec/settings.md#controls).
// The mode of the look page is a Select (settings_mode_select_test.go), so the metrics of a Segmented are checked on focusInd, the two-value
// Segmented of the same page.
func TestAChoiceIsTheSegmentedOfTheDesign(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float64 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no %s", name)
		}
		return value
	}
	fieldH, pad, side, textSm := metric("field-h"), metric("set-seg-pad"), metric("set-seg-b-pad"), metric("set-text-sm")
	textBase := declared.ChromeNumber("text-base", "px")
	f := opened(t)
	size := f.settingValues()["size"].(float64)
	border := float64(f.palette().BorderWidth)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	tree := f.tester.ElementTree()
	box, ok := exposedNode(tree, "core.settings-tab.segmented", "focusInd")
	if !ok {
		t.Fatalf("the choice focusInd has no Segmented box core.settings-tab.segmented in %q", f.tester.Texts())
	}
	near := func(what string, got float32, want float64) {
		t.Helper()
		if math.Abs(float64(got)-want) > 0.01 {
			t.Errorf("%s is %v, want %v", what, got, want)
		}
	}
	near("the height of the Segmented box", box.Bounds.H, fieldH)
	var previous ui.Rect
	for index, value := range []struct{ id, label string }{{"border", "border"}, {"corner", "corner"}} {
		segment, ok := exposedNode(tree, "core.settings-tab.choice", "focusInd:"+value.id)
		if !ok {
			t.Fatalf("no segment focusInd:%s in %q", value.id, f.tester.Texts())
		}
		near("the height of the segment "+value.id, segment.Bounds.H, fieldH-2*(border+pad))
		near("the top of the segment "+value.id+" in the box", segment.Bounds.Y-box.Bounds.Y, border+pad)
		if index == 0 {
			near("the start of the first segment in the box", segment.Bounds.X-box.Bounds.X, border+pad)
		} else {
			near("the gap between the segments", segment.Bounds.X-(previous.X+previous.W), pad)
		}
		weight := 400
		if value.id == f.settingValues()["focusInd"] {
			weight = 600
		}
		var label float32
		ui.NewTester(func(c *ui.Context) {
			label, _ = c.MeasureText(0, ui.Span{Text: value.label, Font: declared.ChromeValue("ui-font"), Size: float32(size * textSm / textBase), Weight: weight})
		}, 400, 300).Frame()
		near("the width of the segment "+value.id+" beyond its label", segment.Bounds.W-label, 2*side)
		previous = segment.Bounds
	}
}

// A stepper is the .set-stepper box of packages/workbench/settings.css: its − and + buttons are set-step-w wide and fill the box inside
// its border, with no gap and no padding (docs/spec/settings.md#controls).
func TestAStepperHasNoGapAndNoPadding(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	stepW, _ := declared.Metric("set-step-w")
	fieldH, _ := declared.Metric("field-h")
	f := opened(t)
	border := float64(f.palette().BorderWidth)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	tree := f.tester.ElementTree()
	box, ok := exposedNode(tree, "core.settings-tab.stepper", "size")
	if !ok {
		t.Fatalf("no stepper box of size in %q", f.tester.Texts())
	}
	down, ok := exposedNode(tree, "core.settings-tab.step", "size:down")
	if !ok {
		t.Fatalf("no − button of size in %q", f.tester.Texts())
	}
	up, ok := exposedNode(tree, "core.settings-tab.step", "size:up")
	if !ok {
		t.Fatalf("no + button of size in %q", f.tester.Texts())
	}
	for _, check := range []struct {
		what      string
		got, want float64
	}{
		{"the start of − in the box", float64(down.Bounds.X - box.Bounds.X), border},
		{"the end of + in the box", float64(box.Bounds.X + box.Bounds.W - up.Bounds.X - up.Bounds.W), border},
		{"the top of − in the box", float64(down.Bounds.Y - box.Bounds.Y), border},
		{"the height of −", float64(down.Bounds.H), fieldH - 2*border},
		{"the width of −", float64(down.Bounds.W), stepW},
	} {
		if math.Abs(check.got-check.want) > 0.01 {
			t.Errorf("%s is %v, want %v", check.what, check.got, check.want)
		}
	}
}
