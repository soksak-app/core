package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// TestAnEmptySetNameShowsTheLineUnderTheNameField checks that the name field of the set editor shows the line 이름이 필요하다. while its
// text is empty, and that the store refuses the empty commit so the stored name 새 세트 stays (docs/spec/settings.md#sidebar-sets).
func TestAnEmptySetNameShowsTheLineUnderTheNameField(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	f.run("core.focus.set", map[string]any{"name": "core.settings-tab.set-title", "index": 0})
	f.settle()
	// The name 새 세트 is four characters; the backspace keys empty the field.
	for range 4 {
		f.tester.Key(0, ui.KeyBackspace)
		f.settle()
	}
	if !hasText(f, "이름이 필요하다.") {
		t.Fatalf("the empty name shows no line; the texts are %q", f.tester.Texts())
	}
	// The commit of the empty text is refused: the line leaves the field and the stored name 새 세트 is drawn again.
	// The refusal is recorded once as an error, so the frame is drawn without the settle that fails on recorded errors.
	f.tester.Key(0, ui.KeyEnter)
	f.pending.drain(f.t)
	f.tester.Frame()
	if errors := f.host.written("workbench.record.error"); len(errors) != 1 {
		t.Fatalf("the shell recorded %v, want the refusal once", errors)
	}
	if hasText(f, "이름이 필요하다.") {
		t.Fatalf("the line stays after the refused commit; the texts are %q", f.tester.Texts())
	}
	if !hasText(f, "새 세트") {
		t.Fatalf("the stored name 새 세트 is not drawn after the refused commit; the texts are %q", f.tester.Texts())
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
