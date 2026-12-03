package workbench

import (
	"testing"
)

// The close mark of a toast that stays is the design's ghost close button (docs/design/settings-projects-plugins.html, UI.button with variant ghost, size sm and
// icon close): fg2 at rest, and fg when the button is hovered (.c-btn.ghost, line 180, and .c-btn.ghost:hover, line 181).
func TestTheToastCloseMarkIsFg2AtRestAndFgWhenHovered(t *testing.T) {
	palette := mustDefaultPalette(t)
	shell := &Shell{palette: palette}
	if got := shell.toastCloseColor(false); got != palette.Fg2 {
		t.Errorf("at rest: the close mark color = %v, want the fg2 token %v", got, palette.Fg2)
	}
	if got := shell.toastCloseColor(true); got != palette.Fg {
		t.Errorf("hovered: the close mark color = %v, want the fg token %v", got, palette.Fg)
	}
}

// The label of the edge button of a hidden side is the design .edge (docs/design/settings-projects-plugins.html line 72): fg3 at rest, and fg when the
// button is hovered (.edge:hover, the second rule).
func TestTheSidebarEdgeLabelIsFg3AtRestAndFgWhenHovered(t *testing.T) {
	palette := mustDefaultPalette(t)
	shell := &Shell{palette: palette}
	if got := shell.sidebarEdgeLabelColor(false); got != palette.Fg3 {
		t.Errorf("at rest: the edge label color = %v, want the fg3 token %v", got, palette.Fg3)
	}
	if got := shell.sidebarEdgeLabelColor(true); got != palette.Fg {
		t.Errorf("hovered: the edge label color = %v, want the fg token %v", got, palette.Fg)
	}
}

// mustDefaultPalette reads the palette of the default theme from the declarations.
func mustDefaultPalette(t *testing.T) Palette {
	t.Helper()
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	return palette
}
