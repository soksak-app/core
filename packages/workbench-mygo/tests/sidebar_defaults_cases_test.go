package workbench_test

import (
	"encoding/json"
	"os"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// TestEachSharedSidebarDefaultsCaseGivesItsEffectiveLists runs the shared cases of the effective default sidebar sets and links
// (docs/spec/cases/sidebar-defaults.json, docs/spec/plugins.md#default-sidebar-sets): the sidebars of the environment declaration stand
// beside the defaults of the loaded plugins, each replacing only the default of the same id or the same {place, plugin}.
// contract: sidebar.defaults.cases-give-the-effective-lists
func TestEachSharedSidebarDefaultsCaseGivesItsEffectiveLists(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/sidebar-defaults.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Plugins []json.RawMessage `json:"plugins"`
		Cases   []struct {
			Name     string          `json:"name"`
			Sidebars json.RawMessage `json:"sidebars"`
			Sets     json.RawMessage `json:"sets"`
			Links    json.RawMessage `json:"links"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("sidebar-defaults.json: %v", err)
	}
	var installed []workbench.InstalledPlugin
	for _, raw := range file.Plugins {
		var plugin workbench.InstalledPlugin
		if err := json.Unmarshal(raw, &plugin.Manifest); err != nil {
			t.Fatalf("sidebar-defaults.json plugin: %v", err)
		}
		var named struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(raw, &named); err != nil {
			t.Fatal(err)
		}
		plugin.ID = named.ID
		installed = append(installed, plugin)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			environment := []byte(`{}`)
			if c.Sidebars != nil {
				environment = append(append([]byte(`{"sidebars":`), c.Sidebars...), '}')
			}
			sets, links, err := workbench.EffectiveSidebars(environment, installed)
			if err != nil {
				t.Fatal(err)
			}
			var wantSets []workbench.SidebarSet
			var wantLinks []workbench.SidebarLink
			if err := json.Unmarshal(c.Sets, &wantSets); err != nil {
				t.Fatal(err)
			}
			if err := json.Unmarshal(c.Links, &wantLinks); err != nil {
				t.Fatal(err)
			}
			gotSets, gotLinks := encoded(t, sets), encoded(t, links)
			expectSets, expectLinks := encoded(t, wantSets), encoded(t, wantLinks)
			if gotSets != expectSets || gotLinks != expectLinks {
				t.Fatalf("the effective lists are %s and %s, want %s and %s", gotSets, gotLinks, expectSets, expectLinks)
			}
		})
	}
}

// encoded is the JSON text of value.
func encoded(t *testing.T, value any) string {
	t.Helper()
	text, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	return string(text)
}
