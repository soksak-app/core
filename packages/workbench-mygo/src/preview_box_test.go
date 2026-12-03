package workbench

import "testing"

// The preview container takes its radius and height from the declaration, which holds the design values of .c-pv: a 10 px
// radius and a 128 px height (docs/design/settings-projects-plugins.html, .c-pv; docs/spec/settings.md#look).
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

// The preview head takes the metrics of the card head, which the declaration holds once: the preview holds no duplicate of them.
func TestThePreviewHeadTakesTheCardHeadMetrics(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"set-preview-head-h", "set-preview-head-pad", "set-preview-dot", "set-preview-head-text-at-base"} {
		if _, ok := declared.Metric(name); ok {
			t.Errorf("the declaration holds the duplicate %s; the preview head reads the card head metric instead", name)
		}
	}
}
