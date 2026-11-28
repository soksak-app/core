package workbench

import "testing"

// The preview container takes its radius and height from the declaration, which holds the design values of .c-pv: a 10 px
// radius and a 128 px height (settings-36 11.html, .c-pv; docs/spec/settings.md#look).
func TestThePreviewContainerTakesTheDesignRadiusAndHeight(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	radius, ok := declared.Metric("set-preview-radius")
	if !ok || radius != 10 {
		t.Errorf("the preview radius = %v (declared %v), want 10", radius, ok)
	}
	height, ok := declared.Metric("set-preview-height")
	if !ok || height != 128 {
		t.Errorf("the preview height = %v (declared %v), want 128", height, ok)
	}
}
