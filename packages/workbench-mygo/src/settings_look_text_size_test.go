package workbench

import "testing"

// The text size steps row is named by the label that the specification gives it, not by its key (docs/spec/settings.md#pages).
func TestTheTextSizeStepsRowIsNamedByItsLabel(t *testing.T) {
	_, name := lookControl(lookModel(t), "textSize")
	if want := "글자 크기 단계"; name != want {
		t.Fatalf("the text size steps row is named %q; want %q", name, want)
	}
}
