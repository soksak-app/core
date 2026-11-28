package workbench_test

import "testing"

// The look page draws its preview of the cards and every value of its declared mode choice (docs/spec/settings.md#pages).
func TestTheLookPageDrawsItsPreviewOfTheCards(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	for _, text := range []string{"터미널", "브라우저", "~/project $ claude", "GET /settings   200"} {
		if _, ok := f.tester.Find(text); !ok {
			t.Errorf("the look page draws no preview text %q; the texts are %q", text, f.tester.Texts())
		}
	}
}

// The mode choice of the look page offers the three values of its declaration, system among them.
func TestTheModeChoiceOfTheLookPageOffersEveryDeclaredValue(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	for _, text := range []string{"어두움", "밝음", "시스템 따름"} {
		if _, ok := f.tester.Find(text); !ok {
			t.Errorf("the mode choice draws no value %q; the texts are %q", text, f.tester.Texts())
		}
	}
}
