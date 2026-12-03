package workbench

import (
	"testing"
)

// The icon switches of the title bar are fg2 at rest and when on, and fg when hovered: the cascade of the design
// (docs/design/settings-projects-plugins.html) gives .c-btn.ghost (line 180, fg2) the later place over .tb-tg[aria-pressed=true] (line 87, fg), so the
// pressed switch resolves to fg2, and only .c-btn.ghost:hover:not(:disabled) (line 181, fg) changes the colour.
func TestTheChromeIconSwitchColorIsFg2AtRestAndFgWhenHoveredOrOn(t *testing.T) {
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
		want        string
	}{
		{"at rest", false, false, "fg2"},
		{"hovered", false, true, "fg"},
		{"on", true, false, "fg2"},
		{"on and hovered", true, true, "fg"},
	}
	for _, tc := range cases {
		got := shell.actColor(tc.on, tc.hovered)
		want := palette.Fg2
		if tc.want == "fg" {
			want = palette.Fg
		}
		if got != want {
			t.Errorf("%s: the icon switch color = %v, want the %s token %v", tc.name, got, tc.want, want)
		}
	}
}
