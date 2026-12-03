package workbench_test

import (
	"fmt"
	"testing"
)

// The mode choice of the look page is a Select of the design (docs/design/settings-projects-plugins.html, type select): it draws its current value, and its
// choice offers the three values of its declaration in order, system among them (docs/spec/settings.md#controls).
func TestTheModeChoiceOfTheLookPageOffersEveryDeclaredValue(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	if _, ok := f.tester.Find("어두움"); !ok {
		t.Errorf("the mode select draws no current value 어두움; the texts are %q", f.tester.Texts())
	}
	for _, control := range f.modal().Controls {
		if control.Key != nil && *control.Key == "mode" && control.Name == "core.settings-tab.choice" {
			if got := fmt.Sprint(control.Options); got != "[dark light system]" {
				t.Errorf("the mode choice offers %s, want [dark light system]", got)
			}
			return
		}
	}
	t.Errorf("the look page has no choice of the mode")
}
