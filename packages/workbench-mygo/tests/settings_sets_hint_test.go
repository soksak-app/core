package workbench_test

import "testing"

// TestTheSectionOptionsShowThePluginIdAsTheirHint checks that each option of the section select of the set editor shows the id of its plugin as the hint
// after its label (docs/spec/settings.md#sidebar-sets).
func TestTheSectionOptionsShowThePluginIdAsTheirHint(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.run("core.settings-tab.edit", map[string]any{"set": "set-1"})
	f.click("core.settings-tab.add", "add:set-1")
	if !hasText(f, "acme") {
		t.Fatalf("the options of 섹션 추가… show no plugin id as a hint; the texts are %q", f.tester.Texts())
	}
}
