package workbench

import (
	"testing"
)

// The icon switches of the title bar are fg2 at rest, and fg when hovered or on, as the design's .c-btn.ghost, its hover and
// .tb-tg[aria-pressed=true] draw them (settings-36 11.html, docs/spec/settings.md#opening-and-closing).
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
		{"on", true, false, "fg"},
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
