package workbench

import (
	"encoding/json"
	"strings"
	"testing"
)

// A key that two items of one plugin declare is refused by name at load, because the first item would otherwise win silently.
func TestADeclaredPluginKeyDeclaredTwiceIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"demo","version":"0.0.1","manifest":{"name":"Demo","description":"Demo.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false},{"component":"Toggle","label":"B","key":"flag","default":true}]}]}]}}]}`)
	_, _, err := readLoadedPlugins(installed, []byte(`{"settings":{}}`))
	want := "plugin demo: setting flag is declared twice"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Fatalf("readLoadedPlugins error = %v; want it to contain %q", err, want)
	}
}

// An environment value for a key that the plugin does not declare is refused by name at load, and no value is dropped silently.
func TestAEnvironmentSettingNotDeclaredIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"demo","version":"0.0.1","manifest":{"name":"Demo","description":"Demo.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false}]}]}]}}]}`)
	_, _, err := readLoadedPlugins(installed, []byte(`{"settings":{"demo":{"ghost":1}}}`))
	want := "plugin demo: environment setting ghost is not declared by the plugin"
	if err == nil || !strings.Contains(err.Error(), want) {
		t.Fatalf("readLoadedPlugins error = %v; want it to contain %q", err, want)
	}
}

// A plugin whose settings page names a component that mygo does not draw yet is refused alone, by name, and the other plugins of the
// document remain (docs/spec/settings.md#declarations).
func TestAPluginPageWithAComponentMygoDoesNotDrawIsRefusedAlone(t *testing.T) {
	installed := []byte(`{"plugins":[` +
		`{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false},{"component":"Badge","label":"B","source":"decl.state"}]}]}]}},` +
		`{"id":"ok","version":"0.0.1","manifest":{"name":"Ok","description":"Ok.","settings":[{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Toggle","label":"A","key":"flag","default":false}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	var document struct {
		Plugins []struct {
			ID string `json:"id"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal(kept, &document); err != nil {
		t.Fatal(err)
	}
	if len(document.Plugins) != 1 || document.Plugins[0].ID != "ok" {
		t.Fatalf("the plugins that remain are %+v; want only ok", document.Plugins)
	}
	want := "settings: plugin decl page main item 1: component Badge is not drawn on mygo"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// A plugin whose settings page names a component that is not in the component set is refused alone, by name.
func TestAPluginPageWithAnUnknownComponentIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Dial","label":"D","key":"dial"}]}]}]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component Dial is not in the component set"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}

// A plugin page with a Search item is not refused for a component that mygo does not draw yet.
func TestAPluginPageWithASearchItemIsNotRefused(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"Search","label":"Find","command":"decl.find","placeholder":"설정 찾기"}]}]}]}}]}`)
	kept, refused, err := dropUndrawn(installed)
	if err != nil || len(refused) != 0 || len(kept) == 0 || !strings.Contains(string(kept), `"decl"`) {
		t.Fatalf("dropUndrawn refused the Search page: kept %s, refused %v, error %v", kept, refused, err)
	}
}
