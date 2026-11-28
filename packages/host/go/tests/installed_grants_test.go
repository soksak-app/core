package host_test

import (
	"reflect"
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
		"plugins/alpha/1.0.0/plugin.json": `{"id": "alpha", "grants": [{"sidecar": "@scope/other", "setting": "assets"}]}`,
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
