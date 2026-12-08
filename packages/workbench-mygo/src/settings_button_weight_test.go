package workbench

import "testing"

// The label of a settings button has the declared set-btn-weight, which the web .set-btn reads too (docs/spec/settings.md#controls).
func TestTheLabelOfASettingsButtonHasTheDeclaredWeight(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatalf("the declarations are refused: %v", err)
	}
	s := &Shell{settings: store, settingsTab: newSettingsTab(), options: ShellOptions{Declared: declared}}
	want := declared.ChromeNumber("set-btn-weight", "")
	look := s.buttonLook("secondary", false, false, s.readSettingsPane())
	if float64(look.Weight) != want {
		t.Fatalf("the button label has weight %v, want the declared weight %v", look.Weight, want)
	}
}

// The primary Button keeps the accent under the pointer, a step lighter, as the design .c-btn.primary:hover lights it by brightness
// 1.08 (docs/design/settings-projects-plugins.html line 179): its fill and its edge turn rail with acc-fg mixed in at
// set-primary-hover-mix, and the label stays acc-fg, as the page draws it.
func TestThePrimaryButtonIsRailWithAccFgMixedInWhenHovered(t *testing.T) {
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatalf("the declarations are refused: %v", err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{settings: store, settingsTab: newSettingsTab(), options: ShellOptions{Declared: declared}, palette: palette}
	look := s.buttonLook("primary", true, false, s.readSettingsPane())
	lit := mixed(palette.AccFg, palette.Rail, s.chromePercent("set-primary-hover-mix"))
	if look.Hover != lit || look.HoverEdge != lit {
		t.Fatalf("the hovered primary Button fills %v with the edge %v, want %v for both", look.Hover, look.HoverEdge, lit)
	}
	if look.HoverInk.A > 0 && look.HoverInk != palette.AccFg {
		t.Fatalf("the hovered primary label is %v, want acc-fg %v", look.HoverInk, palette.AccFg)
	}
}
