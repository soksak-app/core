package host_test

import (
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: installed.grants.reads-folder-grants, installed.grants.refuses-invalid-grants
func TestInstalledGrantsReadsTheValidGrantsAndRefusesTheInvalidOnes(t *testing.T) {
	config := installedFixture(t)
	support.WriteInstalled(t, config, map[string]string{
		"plugins/tty/0.1.0/plugin.json": `{"id": "tty", "dependencies": {"@scope/sidecar-worker": "^0.1.0"},
			"settings": [{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{"id": "s", "label": "S",
				"items": [{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}]}]}],
			"grants": [{"sidecar": "@scope/sidecar-worker", "setting": "assets"}]}`,
		"plugins/alpha/1.0.0/plugin.json":                               `{"id": "alpha", "grants": [{"sidecar": "@scope/other", "setting": "assets"}]}`,
		"sidecars/scope-sidecar-worker/0.1.2/darwin-arm64/sidecar.json": `{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}`,
	})
	grants, err := host.InstalledGrants(config)
	if err != nil {
		t.Fatal(err)
	}
	want := []host.PluginGrants{
		{Plugin: "alpha", Error: "plugin alpha: grant sidecar @scope/other is not a dependency"},
		{Plugin: "tty", Grants: []host.PluginGrant{{Sidecar: "@scope/sidecar-worker", Setting: "assets"}}},
	}
	if !reflect.DeepEqual(grants, want) {
		t.Fatalf("grants = %+v, want %+v", grants, want)
	}
}

// contract: installed.grants.refuses-invalid-grants
func TestInstalledGrantsRefusesTheGrantsThatAreNotServableOrNotWellFormed(t *testing.T) {
	config := t.TempDir()
	setting := `"settings": [{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{"id": "s", "label": "S",
		"items": [{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}]}]}]`
	support.WriteInstalled(t, config, map[string]string{
		"plugins/installed.json": `{"format": 3, "plugins": {
			"beta": {"version": "1.0.0", "path": "plugins/beta/1.0.0", "enabled": true, "sidecars": {"@scope/quiet": "^0.1.0"}},
			"delta": {"version": "1.0.0", "path": "plugins/delta/1.0.0", "enabled": true, "sidecars": {}},
			"gamma": {"version": "1.0.0", "path": "plugins/gamma/1.0.0", "enabled": true, "sidecars": {}},
			"tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {"@scope/worker": "^0.1.0"}}},
			"sidecars": {"@scope/quiet": {"version": "0.1.0", "path": "sidecars/scope-quiet/0.1.0/darwin-arm64"},
			"@scope/worker": {"version": "0.1.2", "path": "sidecars/scope-worker/0.1.2/darwin-arm64"}}}`,
		"plugins/beta/1.0.0/package.json":  `{"name": "plugin-beta"}`,
		"plugins/delta/1.0.0/package.json": `{"name": "plugin-delta"}`,
		"plugins/gamma/1.0.0/package.json": `{"name": "plugin-gamma"}`,
		"plugins/tty/0.1.0/package.json":   `{"name": "@scope/plugin-tty"}`,
		"plugins/beta/1.0.0/plugin.json": `{"id": "beta", "dependencies": {"@scope/quiet": "^0.1.0"}, ` + setting + `,
			"grants": [{"sidecar": "@scope/quiet", "setting": "assets"}]}`,
		"plugins/delta/1.0.0/plugin.json": `{"id": "delta", ` + setting + `, "grants": ["assets"]}`,
		"plugins/gamma/1.0.0/plugin.json": `{"id": "gamma", ` + setting + `, "grants": null}`,
		"plugins/tty/0.1.0/plugin.json": `{"id": "tty", "dependencies": {"@scope/worker": "^0.1.0"}, ` + setting + `,
			"grants": [{"sidecar": "@scope/worker", "setting": "assets"}]}`,
		"sidecars/scope-quiet/0.1.0/darwin-arm64/sidecar.json":  `{"executable": "build/quiet", "protocol": 1, "displayName": "soksak://sidecar/quiet"}`,
		"sidecars/scope-worker/0.1.2/darwin-arm64/sidecar.json": `{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}`,
	})
	grants, err := host.InstalledGrants(config)
	if err != nil {
		t.Fatal(err)
	}
	want := []host.PluginGrants{
		{Plugin: "beta", Error: "sidecar @scope/quiet: does not serve folder grant requests"},
		{Plugin: "delta", Error: "plugin delta: grant must be an object"},
		{Plugin: "gamma", Error: "plugin gamma: grants must be an array"},
		{Plugin: "tty", Grants: []host.PluginGrant{{Sidecar: "@scope/worker", Setting: "assets"}}},
	}
	if !reflect.DeepEqual(grants, want) {
		t.Fatalf("grants = %+v, want %+v", grants, want)
	}
}

// contract: installed.grants.refuses-invalid-grants
func TestInstalledGrantsFailsTheReadOfAPluginJSONThatDoesNotParse(t *testing.T) {
	config := t.TempDir()
	support.WriteInstalled(t, config, map[string]string{
		"plugins/installed.json":         `{"format": 3, "plugins": {"tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}`,
		"plugins/tty/0.1.0/package.json": `{"name": "@scope/plugin-tty"}`,
		"plugins/tty/0.1.0/plugin.json":  `{"id": "tty", "settings": "not a list"}`,
	})
	_, err := host.InstalledGrants(config)
	want := filepath.Join(config, "plugins", "tty", "0.1.0", "plugin.json") + ": plugin.json does not parse: "
	if err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("err = %v, want a read error that starts with %q", err, want)
	}
}
