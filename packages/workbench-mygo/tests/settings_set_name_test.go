package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// TestAnEmptySetNameShowsTheLineUnderTheNameField checks that the name field of the set editor shows the text-error line core.settings-tab.text-error while its
// text is empty, and that the empty commit runs no command, so no error is recorded and the stored name of the new set stays (docs/spec/settings.md#sidebar-sets).
func TestAnEmptySetNameShowsTheLineUnderTheNameField(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.set-title", "index": 0})
	f.settle()
	// The name of the new set is four characters; the backspace keys empty the field.
	for range 4 {
		f.tester.Key(0, ui.KeyBackspace)
		f.settle()
	}
	if !hasText(f, "이름이 필요하다.") {
		t.Fatalf("the empty name shows no line; the texts are %q", f.tester.Texts())
	}
	// The commit of the empty text is refused as the web Text refuses it: no command runs, so no error is recorded, and the field keeps the
	// typed empty text with its line (docs/spec/settings.md#controls).
	f.tester.Key(0, ui.KeyEnter)
	f.pending.drain(f.t)
	f.tester.Frame()
	if errors := f.host.written("workbench.record.error"); len(errors) != 0 {
		t.Fatalf("the shell recorded %v for a refused commit that runs no command", errors)
	}
	if !hasText(f, "이름이 필요하다.") {
		t.Fatalf("the line leaves the field after the refused commit; the texts are %q", f.tester.Texts())
	}
}

// hasText tells whether a text is drawn.
func hasText(f *shellFixture, text string) bool {
	for _, drawn := range f.tester.Texts() {
		if drawn == text {
			return true
		}
	}
	return false
}

// TestAnEmptySetNameDrawsItsLineAsTheTextErrorElement checks that the line under an empty name field is the element
// core.settings-tab.text-error of the set title, as the web draws it (packages/workbench/settings-components.js helpLine), so that
// the element is exposed and read by a test.
func TestAnEmptySetNameDrawsItsLineAsTheTextErrorElement(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.set-title", "index": 0})
	f.settle()
	for range 4 {
		f.tester.Key(0, ui.KeyBackspace)
		f.settle()
	}
	lines := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.text-error")
	if len(lines) != 1 {
		t.Fatalf("the empty name has %d core.settings-tab.text-error elements, want 1; the texts are %q", len(lines), f.tester.Texts())
	}
	if !hasText(f, "이름이 필요하다.") {
		t.Fatalf("the element does not draw the line 이름이 필요하다.; the texts are %q", f.tester.Texts())
	}
}
