package workbench_test

import (
	"slices"
	"testing"
)

// menuPluginsShell opens the settings tab of a window that loaded alpha of the category terminal, which declares no setting, beside the
// disabled plugin beta, with three plugin folders and without a registry.
func menuPluginsShell(t *testing.T) *shellFixture {
	t.Helper()
	plugins := &pluginsHost{folders: 3, plugins: map[string]map[string]any{
		"alpha": {"version": "1.0.0", "enabled": true, "sidecars": map[string]string{}},
		"beta":  {"version": "1.0.0", "enabled": false, "sidecars": map[string]string{}}}}
	f := pluginShell(t, plugins, `{"plugins":[{"id":"alpha","package":"@acme/plugin-alpha","version":"1.0.0","folder":"/plugins/alpha/1.0.0","manifest":{"maker":"acme","id":"alpha","name":"Alpha","description":"Runs a shell.","mark":"A","icon":"<path/>","surface":{"composition":{"kind":"view","page":"ui/page.html","regions":[{"name":"page","kind":"document","input":"native"}],"overlays":[]}},"categories":["terminal"]}}]}`)
	f.run("core.settings.open", nil)
	return f
}

// contract: settings.menu.lists-every-installed-plugin
func TestTheMenuListsEveryInstalledPluginWithItsState(t *testing.T) {
	f := menuPluginsShell(t)
	var items []string
	for _, control := range f.controlsOf() {
		if control.Name == "core.settings-tab.plugin-item" {
			items = append(items, *control.Key+" "+control.Badge)
		}
	}
	if want := []string{"plugin:alpha ", "plugin:beta 꺼짐"}; !slices.Equal(items, want) {
		t.Fatalf("the plugin items with their badges are %q, want %q", items, want)
	}
	if dots := len(exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.dot")); dots != 1 {
		t.Fatalf("%d items show the dot of an enabled plugin, want the one of alpha", dots)
	}
}

// contract: settings.menu.shows-the-plugin-counts
func TestTheMenuShowsTheFolderCountAndTheCatalogCount(t *testing.T) {
	f := menuPluginsShell(t)
	badges := map[string]string{}
	for _, control := range f.controlsOf() {
		if control.Name == "core.settings-tab.nav" && control.Key != nil {
			badges[*control.Key] = control.Badge
		}
	}
	if badges["nav:installed"] != "3" || badges["nav:browse"] != "2" {
		t.Fatalf("the counts are %q and %q, want 3 and 2", badges["nav:installed"], badges["nav:browse"])
	}
}

// contract: settings.installed.category-of-a-local-plugin
func TestTheRowOfALocalPluginShowsTheCategoryOfItsManifest(t *testing.T) {
	f := menuPluginsShell(t)
	f.run("core.settings-tab.nav", map[string]string{"page": "installed"})
	if _, ok := deepestText(f.tester.ElementTree(), "터미널 · alpha · v1.0.0"); !ok {
		t.Fatal("no meta line 터미널 · alpha · v1.0.0")
	}
}
