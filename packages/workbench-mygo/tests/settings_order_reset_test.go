package workbench_test

import (
	"slices"
	"strings"
	"testing"
)

// In the project scope the workspace list resets the overridden keys of its list in one button, with the keys of the
// overridden side links and sidebarOrder as its keys (docs/spec/settings.md#order-rows).
func TestTheWorkspaceProjectResetIsOneButtonWithTheOverriddenKeys(t *testing.T) {
	f := newShell(t, acme())
	f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sidebarOrder": []any{"top", "left", "right", "bottom"}}, "scope": "project"})
	f.run("core.settings.link", map[string]any{"place": "left", "set": "set-1", "scope": "project"})
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	var resets, keys []string
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.reset" && strings.HasSuffix(control.Label, " 값 지우기") {
			resets = append(resets, control.Label)
			if control.Command != nil {
				for _, key := range control.Command.Params["keys"].([]any) {
					keys = append(keys, key.(string))
				}
			}
		}
	}
	if len(resets) != 1 {
		t.Fatalf("the workspace list has %d project reset buttons, want 1", len(resets))
	}
	if want := []string{"links", "sidebarOrder"}; !slices.Equal(keys, want) {
		t.Fatalf("the reset button names the keys %q, want %q", keys, want)
	}
}
