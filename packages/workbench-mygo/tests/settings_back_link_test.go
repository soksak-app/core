package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The back link of a plugin page is settingsBackLink of docs/spec/components/settings.json: set-back-pad-y above and below its line at
// set-text-sm, and set-back-space between it and the name of the plugin under it (docs/spec/settings.md#plugin-page, F1987-7.36).
func TestTheBackLinkIsSettingsBackLinkAboveTheName(t *testing.T) {
	document := `{"plugins":[{"id":"decl","package":"decl","version":"1.0.0","folder":"/installed/plugin","manifest":{"maker": "acme", "id":"decl","name":"Name of decl",` +
		`"description":"The description of decl in its manifest.","mark":"m","icon":"<path d=\"M1 1h14\"/>","surface":{"composition":{"kind":"view","page":"a.html"}}}}]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:decl")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	space := float32(declared.ChromeNumber("set-back-space", "px"))
	back := f.box("core.settings-tab.back", "plugin-back")
	title := f.box("core.settings-tab.title", "")
	if gap := title.Y - (back.Y + back.H); gap < space-1 {
		t.Errorf("the name starts %v below the back link, want at least set-back-space %v", gap, space)
	}
}
