package workbench_test

import "testing"

// The value box of a Slider is the input of the component set: its fill is the page background of the theme, bg, as the design's
// .c-num takes the input look of .c-input (docs/spec/settings.md#controls), not the fixed color of the plain controls.
func TestASliderValueBoxFillIsTheThemeBackground(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Slider","label":"단계","key":"amount","default":3,"min":0,"max":9,"step":1,"unit":"개"}`)
	box := f.box("core.settings-tab.number-value", "acme.amount")
	got, want := f.pixelOf(box.X+box.W-3, box.Y+box.H/2), opaque(f.palette().Bg)
	if !near(got, want) {
		t.Fatalf("the Slider value box fill is %v, want the theme background %v", got, want)
	}
}
