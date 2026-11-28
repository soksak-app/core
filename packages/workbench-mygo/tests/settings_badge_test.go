package workbench_test

import "testing"

// A Badge of the settings is the .set-badge of the component set: a pill of set-badge-h high with the tone at set-badge-mix of its fill
// (docs/spec/settings.md#controls).
func TestASettingsBadgeIsThePillOfTheComponentSet(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"acme.win.order": []any{"top", "left", "right", "bottom"}}, "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.click("core.settings-tab.plugin", "plugin:acme")
	badge, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.override", "override:acme.win.order")
	if !ok {
		t.Fatalf("no badge of the order override; the controls are %+v", f.modal().Controls)
	}
	if want := float32(20); badge.Bounds.H != want {
		t.Fatalf("the badge is %v points high, want set-badge-h %v", badge.Bounds.H, want)
	}
}
