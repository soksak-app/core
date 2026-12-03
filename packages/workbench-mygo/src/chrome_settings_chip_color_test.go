package workbench

import (
	"testing"
)

// The settings chip of the title bar draws its icon and text in the fg token while its tab is in front, and in the fg2 token behind it,
// as the design's .tgroup.on .tchip and .tchip do (docs/design/settings-projects-plugins.html, docs/spec/settings.md#opening-and-closing).
func TestTheSettingsChipDrawsFrontInFgAndBehindInFg2(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	shell := &Shell{palette: palette}
	if got, want := shell.settingsChipColor(true), palette.Fg; got != want {
		t.Fatalf("the settings chip in front = %v, want the fg token %v", got, want)
	}
	if got, want := shell.settingsChipColor(false), palette.Fg2; got != want {
		t.Fatalf("the settings chip behind = %v, want the fg2 token %v", got, want)
	}
}
