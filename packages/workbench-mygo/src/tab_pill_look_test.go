package workbench

import (
	"testing"
)

// The pill of a card tab has the radius of a small control, and its fill is fg at the alpha step alpha-2 when the tab is on, with no fill
// when it is off (the chip look of .tab in docs/design/settings-projects-plugins.html, docs/spec/example-model.md#example-model). The
// look is the generated cardTabPillLook of the spec cardTab.
func TestTheTabPillLookIsTheSelectionFadeWhenOnAndNoFillWhenOff(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	store, err := NewSettingsStore(nil, func(string, map[string]any, []string, func()) {})
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{settings: store, palette: palette, options: ShellOptions{Declared: declared}}
	radius := s.radiusSmall()
	on := s.cardTabPillLook(true)
	if want := s.alpha(palette.Fg, "alpha-2"); !on.filled || on.fill != want {
		t.Fatalf("the selected tab fill is %v (filled %v), want fg at alpha-2 %v", on.fill, on.filled, want)
	}
	if on.radius != radius {
		t.Fatalf("the selected tab radius is %v, want %v", on.radius, radius)
	}
	off := s.cardTabPillLook(false)
	if off.filled {
		t.Fatalf("an unselected tab draws a fill %v, want none", off.fill)
	}
	if off.radius != radius {
		t.Fatalf("the unselected tab radius is %v, want %v", off.radius, radius)
	}
}
