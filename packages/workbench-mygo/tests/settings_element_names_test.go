package workbench_test

import (
	"encoding/json"
	"strings"
	"testing"
)

// An outdated sidecar is the row element core.settings-tab.plugins.outdated, whose meta line names the sidecar (docs/spec/settings.md#plugins).
func TestAnOutdatedSidecarIsItsRowElement(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{})}
	plugins.plugins = map[string]map[string]any{}
	plugins.outdated = []any{map[string]any{"sidecar": "hello", "running": "1.0.0", "installed": "2.0.0", "sessions": 2}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	control, ok := findControl(f.controlsOf(), "core.settings-tab.plugins.outdated", "hello")
	if !ok || !strings.HasPrefix(control.Label, "사이드카 · hello") {
		t.Fatalf("no row element of the outdated sidecar hello: %+v", f.controlsOf())
	}
}

// A logged-out account shows its login button as the element core.settings-tab.account-login of its row (docs/spec/settings.md#plugins).
func TestALoggedOutAccountShowsItsLoginElement(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedOut}}}
	f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	f.settle()
	for _, control := range f.modal().Controls {
		if control.Name == "core.settings-tab.account-login" {
			return
		}
	}
	t.Fatal("the logged-out account shows no element core.settings-tab.account-login")
}
