package workbench

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The icon switches of the title bar follow the intent of the design .tb-tg (docs/design/settings-projects-plugins.html line 87):
// fg3 at rest and fg when on, and fg when hovered (line 181), so a person sees which switch is on. The hovered switch fills bg4
// (.c-btn.ghost:hover, line 181); a switch at rest has no fill.
func TestTheChromeIconSwitchIsFg3AtRestFgWhenOnOrHoveredAndBg4WhenHovered(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	shell := &Shell{palette: palette}
	cases := []struct {
		name        string
		on, hovered bool
		color, fill ui.Color
	}{
		{"at rest", false, false, palette.Fg3, ui.Color{}},
		{"hovered", false, true, palette.Fg, palette.Bg4},
		{"on", true, false, palette.Fg, ui.Color{}},
		{"on and hovered", true, true, palette.Fg, palette.Bg4},
	}
	for _, tc := range cases {
		if got := shell.actColor(tc.on, tc.hovered); got != tc.color {
			t.Errorf("%s: the icon switch color = %v, want %v", tc.name, got, tc.color)
		}
		if got := shell.actFill(tc.hovered); got != tc.fill {
			t.Errorf("%s: the icon switch fill = %v, want %v", tc.name, got, tc.fill)
		}
	}
}
