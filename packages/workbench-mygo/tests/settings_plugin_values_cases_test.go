package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// settingsPluginValuesCases is the file of the shared cases of the settings that plugins declare
// (docs/spec/cases/settings-plugin-values.json, docs/spec/plugins.md#settings-declarations): the plugin.json of each loaded plugin, the
// settings of the environment declaration, the settings of an environment declaration that the load refuses with an error, the settings
// of an environment declaration whose plugin value of a key the load marks missing with its load error, the applied
// value of a setting before a change, and for each change of a key the error that refuses it, or null for a stored change.
type settingsPluginValuesCases struct {
	Description string            `json:"description"`
	Plugins     []json.RawMessage `json:"plugins"`
	Environment map[string]any    `json:"environment"`
	Loads       []struct {
		Name        string         `json:"name"`
		Environment map[string]any `json:"environment"`
		Error       string         `json:"error"`
	} `json:"loads"`
	Missing []struct {
		Name        string         `json:"name"`
		Environment map[string]any `json:"environment"`
		Key         string         `json:"key"`
		Error       string         `json:"error"`
	} `json:"missing"`
	Defaults []struct {
		Name  string `json:"name"`
		Key   string `json:"key"`
		Value any    `json:"value"`
	} `json:"defaults"`
	Cases []struct {
		Name  string  `json:"name"`
		Key   string  `json:"key"`
		Value any     `json:"value"`
		Error *string `json:"error"`
	} `json:"cases"`
}

// readSettingsPluginValuesCases reads the shared cases of the settings that plugins declare.
func readSettingsPluginValuesCases(t *testing.T) settingsPluginValuesCases {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/settings-plugin-values.json")
	if err != nil {
		t.Fatal(err)
	}
	var file settingsPluginValuesCases
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-plugin-values.json: %v", err)
	}
	return file
}

// settingsPluginValuesHost returns the stored host of a window that loads the plugins of file from the installed document, each
// enabled, with settings as the settings of the environment declaration in the test environment.
func settingsPluginValuesHost(t *testing.T, file settingsPluginValuesCases, settings map[string]any) *storedHost {
	t.Helper()
	var entries []map[string]any
	var ids []string
	for _, manifest := range file.Plugins {
		var head struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(manifest, &head); err != nil {
			t.Fatal(err)
		}
		ids = append(ids, head.ID)
		entries = append(entries, map[string]any{"id": head.ID, "package": head.ID, "version": "1.0.0", "folder": "/installed/plugin",
			"manifest": manifest})
	}
	installed, err := json.Marshal(map[string]any{"plugins": entries})
	if err != nil {
		t.Fatal(err)
	}
	var declaration map[string]any
	if err := json.Unmarshal(environment(t), &declaration); err != nil {
		t.Fatal(err)
	}
	declaration["settings"] = settings
	environmentText, err := json.Marshal(declaration)
	if err != nil {
		t.Fatal(err)
	}
	plugins := enabledPlugins(ids...)
	plugins.core = "1.0.0"
	return &storedHost{installed: string(installed), plugins: plugins, environment: environmentText}
}

// contract: settings.plugin-values.declared-by-the-loaded-plugins
func TestEachSharedSettingsPluginValuesLoadIsRefused(t *testing.T) {
	file := readSettingsPluginValuesCases(t)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range file.Loads {
		_, err := madeShell(t, settingsPluginValuesHost(t, file, c.Environment), declared)
		if err == nil || err.Error() != c.Error {
			t.Errorf("%s: the window starts with %v, not %s", c.Name, err, c.Error)
		}
	}
}

// contract: settings.plugin-values.declared-by-the-loaded-plugins
func TestEachSharedSettingsPluginValuesMissingLoadMarksItsKey(t *testing.T) {
	file := readSettingsPluginValuesCases(t)
	for _, c := range file.Missing {
		f := startCategoryShell(t, settingsPluginValuesHost(t, file, c.Environment))
		shown := 0
		for _, record := range f.shownRecords() {
			if record.text == c.Error {
				shown++
			}
		}
		if shown != 1 {
			t.Errorf("%s: the load error %q shows %d times, want once", c.Name, c.Error, shown)
		}
		if got, ok := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)[c.Key]; ok {
			t.Errorf("%s: the missing setting %s has the value %v", c.Name, c.Key, got)
		}
		f.clickQuiet("core.chrome.settings", "")
		if missing := f.modal().Missing; !slices.Equal(missing, []string{c.Key}) {
			t.Errorf("%s: the missing settings are %q, want %s", c.Name, missing, c.Key)
		}
	}
}

// contract: settings.plugin-values.declared-by-the-loaded-plugins
func TestEachSharedSettingsPluginValuesCaseAppliesItsDefaultRefusesItsChangeOrStoresIt(t *testing.T) {
	file := readSettingsPluginValuesCases(t)
	stored := settingsPluginValuesHost(t, file, file.Environment)
	f := startCategoryShell(t, stored)
	// A plugin that the window refuses to load shows its error, and the cases of its settings would fail for that reason alone.
	for _, event := range f.host.written("workbench.record.error") {
		t.Fatalf("the window showed an error at its start: %v", event["fields"])
	}
	values := func() map[string]any {
		return status[map[string]any](t, f, "core.settings")["values"].(map[string]any)
	}
	for _, c := range file.Defaults {
		if got := values()[c.Key]; !reflect.DeepEqual(got, c.Value) {
			t.Errorf("%s: %s is %v, not %v", c.Name, c.Key, got, c.Value)
		}
	}
	for _, c := range file.Cases {
		writes := len(stored.settings)
		before := values()[c.Key]
		err := f.runQuiet("core.settings.change", map[string]any{"key": c.Key, "value": c.Value, "scope": "common"})
		if c.Error != nil {
			if err == nil || err.Error() != *c.Error {
				t.Errorf("%s: the change answered %v, not %s", c.Name, err, *c.Error)
			}
			if len(stored.settings) != writes {
				t.Errorf("%s: a refused change was stored: %+v", c.Name, stored.settings[writes:])
			}
			if got := values()[c.Key]; !reflect.DeepEqual(got, before) {
				t.Errorf("%s: a refused change changed %s to %v", c.Name, c.Key, got)
			}
			continue
		}
		if err != nil {
			t.Errorf("%s: the change was refused: %v", c.Name, err)
			continue
		}
		if len(stored.settings) != writes+1 || !reflect.DeepEqual(stored.settings[writes]["patch"], map[string]any{c.Key: c.Value}) {
			t.Errorf("%s: the stored changes are %+v", c.Name, stored.settings[writes:])
		}
		if got := values()[c.Key]; !reflect.DeepEqual(got, c.Value) {
			t.Errorf("%s: %s is %v after the change, not %v", c.Name, c.Key, got, c.Value)
		}
	}
}
