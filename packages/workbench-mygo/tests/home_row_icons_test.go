package workbench_test

import "testing"

// The pin and remove buttons of a project row draw their icons, pin and close of the declared icons, and no text glyph
// (docs/design/settings-projects-plugins.html: the row pin ico and the row remove UI.button with icon close).
func TestTheRowPinAndRemoveDrawIconsNotGlyphs(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	for _, glyph := range []string{"★", "☆", "×"} {
		if f.tester.HasText(glyph) {
			t.Errorf("the row draws the text glyph %s, want an icon", glyph)
		}
	}
	// Each icon draws ink inside its button: the pin of a project that is not pinned, and the remove button of the row.
	for _, label := range []string{"위에 고정", "목록에서 빼기"} {
		button, ok := homeButtonNode(f.tester.ElementTree(), label)
		if !ok {
			t.Fatalf("no button %s in the row", label)
		}
		if runs := buttonInkRuns(f, button); len(runs) == 0 {
			t.Errorf("the button %s draws no ink", label)
		}
	}
}
