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
