package workbench_test

import "testing"

// A Text of the settings is the input of the component set: its fill is the page background of the theme, bg, as the design's
// .c-input draws bg3 (docs/spec/settings.md#controls), not the fixed color of the plain controls.
func TestASettingsTextFieldFillIsTheThemeBackground(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Text","label":"이름","key":"name","kind":"text","maxLength":20,"default":"acme"}`)
	box := f.box("core.settings-tab.text", "acme.name")
	got, want := f.pixelOf(box.X+box.W-3, box.Y+box.H/2), opaque(f.palette().Bg)
	if !near(got, want) {
		t.Fatalf("the Text field fill is %v, want the theme background %v", got, want)
	}
}
