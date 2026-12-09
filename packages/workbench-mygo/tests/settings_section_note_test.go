package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The note line under the box of a section is the paragraph settingsSectionNote of docs/spec/components/settings.json at set-text-help
// (11.5), as the line under the box of the page of an uninstalled plugin (docs/spec/settings.md#plugin-page, F1987-7.31).
func TestTheNoteUnderTheBoxOfASectionIsTheParagraphSettingsSectionNote(t *testing.T) {
	f := previewWithDependency(t, "zzz")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.plugin", map[string]any{"plugin": "aaa"})
	note, ok := deepestText(f.tester.ElementTree(), "설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.")
	if !ok {
		t.Fatalf("the page has no note line, texts %q", f.tester.Texts())
	}
	if note.Role != ui.RoleParagraph || note.FontSize != 11.5 {
		t.Errorf("the note line is %v at %v points, want a paragraph at 11.5 points", note.Role, note.FontSize)
	}
}
