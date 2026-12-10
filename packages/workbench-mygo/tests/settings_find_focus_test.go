package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The find focus command of the settings tab refuses while the tab is not shown (docs/spec/settings.md#search).
func TestTheSettingsFindFocusRefusesWhileTheTabIsHidden(t *testing.T) {
	f := openedShell(t)
	if _, err := f.answerLater("core.settings-tab.find.focus", nil); err == nil || err.Error() != "the settings tab is not shown" {
		t.Fatalf("the command answered %v", err)
	}
}

// Cmd+F focuses the menu search field of the settings tab while the tab is in front (docs/spec/exposure.md#keyboard-shortcuts).
func TestTheShortcutFocusesTheSettingsSearch(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.run("core.settings.open", nil)
	f.settle()
	f.tester.Key(ui.Cmd, ui.KeyF)
	f.settle()
	// The search field is labelled by its placeholder 설정 찾기, as the page labels it (controlsSearchField, F1987-7.87), so the focus is
	// checked by that label.
	if !f.tester.Focused("설정 찾기") {
		t.Fatal("the settings search has no focus after Cmd+F")
	}
}
