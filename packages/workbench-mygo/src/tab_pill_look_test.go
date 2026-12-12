package workbench

import (
	"testing"
)

// The pill of a card tab has the radius of a small control, and when the tab is on its fill is bg with a border in rule, the design
// .tab.on of the room board (Main.dc.html), with no fill and no border when it is off (docs/spec/example-model.md#card-tabs). The look
// is the generated cardTabPillLook of the spec cardTab.
func TestTheTabPillLookIsBgWithARuleBorderWhenOnAndNoFillWhenOff(t *testing.T) {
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
	if !on.filled || on.fill != palette.Bg || on.border != palette.Rule {
		t.Fatalf("the selected tab fill is %v with the border %v (filled %v), want bg %v with rule %v", on.fill, on.border, on.filled, palette.Bg, palette.Rule)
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
