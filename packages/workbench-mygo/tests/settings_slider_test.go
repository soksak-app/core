package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A slider of the settings tab is the Slider of the component set (.set-slider of packages/workbench/settings.css): the range
// core.settings-tab.set, set-range-h tall, with the track in edge, its filled part and the thumb in rail, and after it by set-slider-gap
// the value box core.settings-tab.number-value of set-num-w by field-h, which shows the value (docs/spec/settings.md#controls).
func TestASliderIsTheSliderOfTheComponentSet(t *testing.T) {
	f := opened(t)
	f.tester.SetSize(1200, 2400)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no metric %s", name)
		}
		return float32(value)
	}
	rangeNode, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", "gap")
	if !ok {
		t.Fatal("the page has no range core.settings-tab.set gap")
	}
	box, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.number-value", "gap")
	if !ok {
		t.Fatal("the page has no value box core.settings-tab.number-value gap")
	}
	r, b := rangeNode.Bounds, box.Bounds
	if r.H != metric("set-range-h") {
		t.Errorf("the range is %v tall, want set-range-h %v", r.H, metric("set-range-h"))
	}
	if b.W != metric("set-num-w") || b.H != metric("field-h") {
		t.Errorf("the value box is %v by %v, want set-num-w %v by field-h %v", b.W, b.H, metric("set-num-w"), metric("field-h"))
	}
	if gap := b.X - (r.X + r.W); gap != metric("set-slider-gap") {
		t.Errorf("the value box stands %v after the range, want set-slider-gap %v", gap, metric("set-slider-gap"))
	}
	// The value stands at the end of the box, before its end padding, which holds the unit (text-align right of .set-num-box), and before the
	// border of .c-input that the box holds inside its width.
	valueEnd := b.X + b.W - f.palette().BorderWidth - metric("set-num-box-pad-end")
	if got := f.inkEnd(b, valueEnd+1); got < valueEnd-1.5 || got > valueEnd+.5 {
		t.Errorf("the value in the box ends at %v, want the end padding at %v", got, valueEnd)
	}
	palette := f.palette()
	y := r.Y + r.H/2
	// The track is read away from its round ends.
	end := metric("set-range-r")
	if got := f.pixelOf(r.X+r.W-2*end, y); got != opaque(palette.Edge) {
		t.Errorf("the end of the track is %v, want edge %v", got, opaque(palette.Edge))
	}
	if got := f.pixelOf(r.X+2*end, y); got != opaque(palette.Rail) {
		t.Errorf("the filled start of the track is %v, want rail %v", got, opaque(palette.Rail))
	}
	// A value typed into the box is sent when the box submits it.
	f.click("core.settings-tab.number-value", "gap")
	f.tester.Key(0, ui.KeyEnd)
	for range 6 {
		f.tester.Key(0, ui.KeyBackspace)
	}
	f.tester.Type("20")
	f.tester.Key(0, ui.KeyEnter)
	f.settle()
	if got := f.settingValues()["gap"]; got != float64(20) {
		t.Fatalf("the gap is %v after a typed 20 and Enter, want 20", got)
	}
}
