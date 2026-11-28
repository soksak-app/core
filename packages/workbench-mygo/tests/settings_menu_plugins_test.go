package workbench_test

import "testing"

// The group of plugins with settings lists no plugin without settings or accounts (docs/spec/settings.md#menu).
func TestTheMenuListsNoPluginWithoutSettings(t *testing.T) {
	plugins := &pluginsHost{registry: "file:///registry/index.json", index: registryOf(map[string][]string{"zzz": {"1.0.0"}}),
		plugins: map[string]map[string]any{"zzz": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, "")
	f.run("core.settings.open", nil)
	if f.has("core.settings-tab.plugin-item", "plugin:zzz") {
		t.Fatal("the menu lists the plugin zzz, which declares no settings")
	}
}
