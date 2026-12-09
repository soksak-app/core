package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The description of a row is the paragraph controlsRowDescription of docs/spec/components/controls.json at set-text-help (11.5) under the
// label of its row (docs/spec/settings.md#rows, F1987-7.32).
func TestTheDescriptionOfARowIsTheParagraphControlsRowDescription(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	description, ok := deepestText(f.tester.ElementTree(), "카드 모서리의 둥글기.")
	if !ok {
		t.Fatalf("the page 모양 has no description of the row 모서리, texts %q", f.tester.Texts())
	}
	label, ok := deepestText(f.tester.ElementTree(), "모서리")
	if !ok {
		t.Fatal("the page 모양 has no row 모서리")
	}
	if description.Role != ui.RoleParagraph || description.FontSize != 11.5 {
		t.Errorf("the description is %v at %v points, want a paragraph at 11.5 points", description.Role, description.FontSize)
	}
	if description.Bounds.Y < label.Bounds.Y+label.Bounds.H {
		t.Errorf("the description stands at %v, above the end %v of its label", description.Bounds.Y, label.Bounds.Y+label.Bounds.H)
	}
}
