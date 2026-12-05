package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// settingsSidebarsCases is the file of the shared cases of the check of the settings sets and links
// (docs/spec/cases/settings-sidebars.json, docs/spec/settings.md#stored-sets-and-links): the plugin.json of each loaded plugin, the
// sidebars of the environment declaration, and for each change of a key the error that refuses it, or null for a stored change.
type settingsSidebarsCases struct {
	Description string `json:"description"`
	Plugins     []struct {
		ID       string `json:"id"`
		Surface  any    `json:"surface"`
		Sections []struct {
			ID string `json:"id"`
		} `json:"sections"`
	} `json:"plugins"`
	Sidebars struct {
		Sets  []workbench.SidebarSet  `json:"sets"`
		Links []workbench.SidebarLink `json:"links"`
	} `json:"sidebars"`
	Cases []struct {
		Name  string  `json:"name"`
		Key   string  `json:"key"`
		Value any     `json:"value"`
		Error *string `json:"error"`
	} `json:"cases"`
}

// contract: settings.sidebars.checked-against-the-loaded-plugins
func TestEachSharedSettingsSidebarsCaseRefusesItsChangeOrStoresIt(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/settings-sidebars.json")
	if err != nil {
		t.Fatal(err)
	}
	// The plugin.json of a plugin holds members that the check does not read, so only the members of the file and of a case are strict.
	var file settingsSidebarsCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("settings-sidebars.json: %v", err)
	}
	var members map[string]json.RawMessage
	if err := json.Unmarshal(text, &members); err != nil {
		t.Fatal(err)
	}
	cases := json.NewDecoder(bytes.NewReader(members["cases"]))
	cases.DisallowUnknownFields()
	if err := cases.Decode(&file.Cases); err != nil {
		t.Fatalf("settings-sidebars.json cases: %v", err)
	}
	for _, c := range file.Cases {
		var writes []saved
		store := settingsStore(t, &writes)
		for _, plugin := range file.Plugins {
			loaded := workbench.LoadedPlugin{ID: plugin.ID, Surface: plugin.Surface != nil}
			for _, section := range plugin.Sections {
				loaded.Sections = append(loaded.Sections, workbench.LoadedSection{ID: section.ID})
			}
			store.Loaded(loaded)
		}
		if err := store.SidebarDefaults(file.Sidebars.Sets, file.Sidebars.Links); err != nil {
			t.Fatal(err)
		}
		if err := store.Begin(nil, nil, ""); err != nil {
			t.Fatal(err)
		}
		err := store.Change(c.Key, c.Value, "common")
		if c.Error != nil {
			if err == nil || err.Error() != *c.Error {
				t.Errorf("%s: the change answered %v, not %s", c.Name, err, *c.Error)
			}
			if len(writes) != 0 {
				t.Errorf("%s: a refused change was stored: %+v", c.Name, writes)
			}
			continue
		}
		if err != nil {
			t.Errorf("%s: the change was refused: %v", c.Name, err)
			continue
		}
		if len(writes) != 1 || !reflect.DeepEqual(writes[0].patch, map[string]any{c.Key: c.Value}) {
			t.Errorf("%s: the stored changes are %+v", c.Name, writes)
		}
	}
}
