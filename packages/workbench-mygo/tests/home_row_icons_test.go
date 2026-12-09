package workbench_test

import (
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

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
	// A row button is named by its project and its action (homeRowPin, homeRowRemove).
	for _, label := range []string{" 위에 고정", " 목록에서 빼기"} {
		button, ok := rowButtonNode(f.tester.ElementTree(), label)
		if !ok {
			t.Fatalf("no button %s in the row", label)
		}
		if runs := buttonInkRuns(f, button); len(runs) == 0 {
			t.Errorf("the button %s draws no ink", label)
		}
	}
}

// rowButtonNode finds the first button whose label ends with action, the name of a row button after its project.
func rowButtonNode(nodes []ui.ElementNode, action string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Role == ui.RoleButton && strings.HasSuffix(node.Label, action) {
			return node, true
		}
		if found, ok := rowButtonNode(node.Children, action); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}
