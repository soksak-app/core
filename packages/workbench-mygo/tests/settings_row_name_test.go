package workbench_test

import "testing"

// The name line of a row is the text controlsRowName of docs/spec/components/controls.json at set-text (12.5) and weight 550, one line
// that ends in an ellipsis (docs/spec/settings.md#rows, F1987-7.34).
func TestTheNameOfARowIsTheTextControlsRowName(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	name, ok := deepestText(f.tester.ElementTree(), "모서리")
	if !ok {
		t.Fatalf("the page 모양 has no row 모서리, texts %q", f.tester.Texts())
	}
	if name.FontSize != 12.5 || name.FontWeight != 550 {
		t.Errorf("the name is %v points at weight %v, want 12.5 at 550", name.FontSize, name.FontWeight)
	}
}
