package workbench_test

import "testing"

// A Search item of a plugin page draws the search field of the settings tab with its placeholder, keyed by its draft key, which is the
// plugin, the page and the position of the item in the page (docs/spec/settings.md#declarations).
func TestAPluginSearchItemDrawsTheSearchFieldOfItsPage(t *testing.T) {
	// The command of the item is a declared command of the exposure, which the binder requires of every command of a control.
	document := `{"plugins":[` + categoryPlugin("decl", declarationPage(
		`{"component":"Search","label":"Find","command":"core.settings-tab.find","placeholder":"설정 찾기"}`)) + `]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	f.run("core.settings-tab.plugin", map[string]string{"plugin": "decl"})
	if got := f.modal().labelsWithKeyPrefix("core.settings-tab.find", "decl/main/0"); len(got) != 1 || got[0] != "설정 찾기" {
		t.Fatalf("the search fields of the page are %q; want one field with the placeholder 설정 찾기", got)
	}
}
