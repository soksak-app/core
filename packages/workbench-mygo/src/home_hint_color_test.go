package workbench

import (
	"testing"
)

// The text that asks for the path of the launcher row is the fg2 token of the palette, which the design draws with .ln-empty
// (docs/design/settings-projects-plugins.html, docs/spec/projects.md#project-folder).
func TestTheLauncherPathHintDrawsTheSecondaryTextToken(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	shell := &Shell{palette: palette}
	if got, want := shell.homeHintColor(), palette.Fg2; got != want {
		t.Fatalf("the launcher path hint color = %v, want the secondary text token %v", got, want)
	}
}
