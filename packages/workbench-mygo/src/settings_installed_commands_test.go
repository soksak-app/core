package workbench

import (
	"encoding/json"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// installedCommandsModel builds the page Installed with renamed declared commands on a shell whose state holds the core update 0.0.9, the
// outdated sidecar hello, the installed plugins db and tty, an update of tty, the missing dependency tty2 of db and a held update of tty.
func installedCommandsModel(t *testing.T, head, list []any) *settingsModel {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	for i, raw := range store.Catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != "installed" {
			continue
		}
		items := page["sections"].([]any)[0].(map[string]any)["items"].([]any)
		items[0].(map[string]any)["commands"], items[1].(map[string]any)["commands"] = head, list
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		store.Catalog.SettingsPages[i] = edited
	}
	version := func(id, versions string) string {
		return `{"id":"` + id + `","package":"plugin-` + id + `","name":"` + strings.ToUpper(id) + `","description":"About ` + id + `.","license":"MIT",` +
			`"repository":"","maker":"soksak","categories":[],"updated":"2026-11-01","versions":[` + versions + `]}`
	}
	entry := func(number, plugins string) string {
		return `{"version":"` + number + `","engines":{"soksak":"^0.0.8"},"sidecars":{},"plugins":` + plugins + `}`
	}
	index := `{"format":3,"plugins":[` + version("db", entry("1.0.0", `{"plugin-tty2":"^1.0.0"}`)) + `,` +
		version("tty", entry("1.0.0", `{}`)+`,`+entry("2.0.0", `{}`)) + `,` + version("tty2", entry("1.0.0", `{}`)) +
		`],"sidecars":[],"packs":[],"revoked":{"plugins":[],"sidecars":[]},"error":null}`
	installed := `{"format":1,"plugins":{"db":{"version":"1.0.0","path":"plugins/db/1.0.0","enabled":true,"sidecars":{}},` +
		`"tty":{"version":"1.0.0","path":"plugins/tty/1.0.0","enabled":false,"sidecars":{}}},"sidecars":{}}`
	state := `{"core":"0.0.8","registry":"file:///registry/index.json","index":` + index + `,"installed":` + installed +
		`,"folders":2,"firstRun":false,"starter":null,"held":[{"plugin":"tty","action":"update","version":"2.0.0","error":"held","sidecars":[]}]}`
	s := &Shell{settings: store, settingsState: newSettingsTab()}
	// The held operation shows its error through the error display, which writes each line to the log of the test.
	s.errors = NewShownErrors(func(line string) { t.Log(line) })
	s.pluginOperations = NewPluginOperations(nil, nil, func() []LoadedPlugin { return nil }, func() map[string]bool { return nil },
		func() map[string]string { return nil }, func() {})
	s.pluginOperations.state = &PluginsState{}
	if err := json.Unmarshal([]byte(state), s.pluginOperations.state); err != nil {
		t.Fatal(err)
	}
	if message := s.pluginOperations.Status().Error; message != nil {
		t.Fatalf("the plugin state of the fixture is refused: %s", *message)
	}
	running, declared := "1.0.0", "2.0.0"
	s.pluginOperations.outdated = []OutdatedSidecar{{Sidecar: "hello", Running: &running, Installed: &declared, Sessions: 1, Surfaces: []string{}}}
	s.appUpdates = NewAppUpdates(nil, nil, s.pluginOperations.State, func() {})
	s.appUpdates.state = &sok.AppUpdateState{}
	if err := json.Unmarshal([]byte(`{"version":"0.0.8","available":{"version":"0.0.9","release":{"url":"https://h/o/r/releases/download/v0.0.9/x.zip","sha256":""}}}`), s.appUpdates.state); err != nil {
		t.Fatal(err)
	}
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if err := s.buildInstalled(b); err != nil {
		t.Fatalf("the page Installed is refused: %v", err)
	}
	return b.model
}

// commandsOfControls are the commands of the controls of the model with the element name, once each, in the order of the page.
func commandsOfControls(model *settingsModel, name string) []string {
	var names []string
	seen := map[string]bool{}
	for _, group := range model.groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Name == name && control.Command != nil && !seen[control.Command.Name] {
					seen[control.Command.Name] = true
					names = append(names, control.Command.Name)
				}
			}
		}
	}
	return names
}

// The PluginHead and the InstalledList of Installed run the commands that their items declare, by position: the head 1 search, 2 filter,
// 3 update-all, 4 release, 5 app-update and 6 replace, the list 1 install, 2 update, 3 enable, 4 disable, 5 open and 6 browse, and a
// held operation runs the row command of its action (docs/spec/settings.md#special-components).
func TestTheHeadAndTheListOfInstalledRunTheirDeclaredCommands(t *testing.T) {
	model := installedCommandsModel(t,
		[]any{"core.settings.set", "core.settings.reset", "core.settings.debug", "core.settings.open", "core.settings.close", "core.settings.change"},
		[]any{"core.settings.sets.create", "core.settings.sets.update", "core.settings.sets.row", "core.settings.sets.delete", "core.settings-tab.undo", "core.settings-tab.back"})
	for name, want := range map[string]string{
		"core.settings-tab.search":              "core.settings.set",
		"core.settings-tab.filter":              "core.settings.reset",
		"core.settings-tab.plugins.update-all":  "core.settings.debug",
		"core.settings-tab.plugins.app-release": "core.settings.open",
		"core.settings-tab.plugins.app-update":  "core.settings.close",
		"core.settings-tab.plugins.replace":     "core.settings.change",
		"core.settings-tab.plugins.switch":      "core.settings.sets.delete core.settings.sets.row",
		"core.settings-tab.plugin":              "core.settings-tab.undo",
		"core.settings-tab.nav":                 "core.settings-tab.back",
		"core.settings-tab.plugins.end":         "core.settings.sets.update",
		"core.settings-tab.plugins.action":      "core.settings.sets.create core.settings.sets.update",
	} {
		if got := strings.Join(commandsOfControls(model, name), " "); got != want {
			t.Errorf("the controls %s run %q; want the declared commands %q", name, got, want)
		}
	}
}

// A plugin whose settings page names PluginHead is refused alone, by name: PluginHead reads the core statuses of the plugin list, which a
// plugin item cannot declare (docs/spec/settings.md#declarations). The criterion changes to this refusal under F1380.
func TestAPluginPageWithInstalledItemsIsRefusedByName(t *testing.T) {
	installed := []byte(`{"plugins":[{"id":"decl","version":"0.0.1","manifest":{"name":"Decl","description":"Decl.","settings":[` +
		`{"id":"main","label":"Main","description":"Main page.","sections":[{"id":"one","label":"One","items":[` +
		`{"component":"PluginHead","label":"Head","source":"core.plugins","commands":["core.settings-tab.search","core.settings-tab.filter","core.plugins.update-all","core.app.release","core.app.update","core.plugins.replace"]},` +
		`{"component":"InstalledList","label":"List","source":"core.plugins","commands":["core.plugins.install","core.plugins.update","core.plugins.enable","core.plugins.disable","core.settings-tab.plugin","core.settings-tab.nav"]}]}]}]}}]}`)
	_, refused, err := dropUndrawn(installed)
	if err != nil {
		t.Fatalf("dropUndrawn returned %v", err)
	}
	want := "settings: plugin decl page main item 0: component PluginHead reads a core status and is not allowed on a plugin page"
	if len(refused) != 1 || refused[0].Error() != want {
		t.Fatalf("refusals are %v; want exactly %q", refused, want)
	}
}
