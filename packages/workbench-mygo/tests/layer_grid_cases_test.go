// The shared cases of the tab of a layer as a tab of its home card in one model (docs/spec/cases/layers.json,
// docs/spec/plugins.md#layers), which the page and the gpuikit workbenches run as well.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"strings"
	"testing"
)

// layerCases is the file of the shared cases of layers.
type layerCases struct {
	Description string              `json:"description"`
	Plugins     map[string][]string `json:"plugins"`
	Start       []struct {
		Card string `json:"card"`
		Tabs []struct {
			Tab    string `json:"tab"`
			Plugin string `json:"plugin"`
		} `json:"tabs"`
		Active string `json:"active"`
	} `json:"start"`
	Cases []struct {
		Name  string `json:"name"`
		Steps []struct {
			Command string         `json:"command"`
			Params  map[string]any `json:"params"`
		} `json:"steps"`
		Grid   map[string][]layerGridTab `json:"grid"`
		Layers []layerHome               `json:"layers"`
		Stored map[string]layerStored    `json:"stored"`
	} `json:"cases"`
}

// layerGridTab is a tab of a content card of core.grid as the cases compare it.
type layerGridTab struct {
	Tab    string `json:"tab"`
	Active bool   `json:"active"`
	Layer  bool   `json:"layer"`
}

// layerStored is a content card of the stored form of core.layout as the cases compare it: its active tab or nil and its tabs, each with
// whether it carries the mark of a layer.
type layerStored struct {
	Active *string `json:"active"`
	Tabs   []struct {
		Tab   string `json:"tab"`
		Layer bool   `json:"layer"`
	} `json:"tabs"`
}

// layerHome is a layer of core.layers as the cases compare it.
type layerHome struct {
	Tab  string `json:"tab"`
	Home string `json:"home"`
}

func TestLayerGridCases(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/layers.json")
	if err != nil {
		t.Fatal(err)
	}
	var file layerCases
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	// A tab of a case is named by its letter, and the window names it tab-<letter six times>.
	id := func(letter string) string { return "tab-" + strings.Repeat(letter, 6) }
	letterOf := func(tab string) string { return strings.TrimPrefix(tab, "tab-")[:1] }
	var plugins []string
	for name, presentations := range file.Plugins {
		declared, _ := json.Marshal(presentations)
		plugins = append(plugins, fmt.Sprintf(`{"id": %q, "package": "@scope/plugin-%s", "version": "1.0.0", "folder": "/installed/plugin",
			"manifest": {"maker": "acme", "id": %q, "name": %q, "description": %q, "mark": "p", "icon": "<path d=\"M1 1h14\"/>",
			"surface": {"presentations": %s, "composition": {"kind": "view", "page": "ui/index.html"}}}}`, name, name, name, name, name, declared))
	}
	document := `{"plugins": [` + strings.Join(plugins, ",") + `]}`
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			var kids []map[string]any
			for _, card := range file.Start {
				var tabs []map[string]any
				for _, tab := range card.Tabs {
					tabs = append(tabs, map[string]any{"id": id(tab.Tab), "plugin": tab.Plugin, "title": tab.Tab, "role": nil,
						"origin": map[string]any{"directory": nil}})
				}
				node := cardNode(card.Card, tabs...)
				node["data"].(map[string]any)["activeId"] = id(card.Active)
				kids = append(kids, kidNode(1/float64(len(file.Start)), node))
			}
			project := map[string]any{"id": "prj-a", "named": 1, "title": "a", "root": "/a", "identity": "identity of /a", "color": "#ffb36b",
				"activeSpaceId": "spc-aaaaaa", "spaces": []map[string]any{treeSpace("spc-aaaaaa", cutNode("x", kids...))}}
			stored := &surfaceHost{}
			stored.installed = document
			stored.projects = []map[string]any{project}
			f := newTabApp(t, stored, document)
			f.command("core.project.activate", map[string]string{"id": "prj-a"})
			for _, step := range kase.Steps {
				params := map[string]any{}
				for key, value := range step.Params {
					if key == "tab" {
						value = id(value.(string))
					}
					params[key] = value
				}
				if _, failure := f.run(outside, step.Command, params); failure != "" {
					t.Fatalf("%s %v was refused: %s", step.Command, params, failure)
				}
			}
			var grid struct {
				Cards []struct {
					ID   string         `json:"id"`
					Tabs []layerGridTab `json:"tabs"`
				} `json:"cards"`
			}
			if err := json.Unmarshal([]byte(f.statusOf("core.grid")), &grid); err != nil {
				t.Fatal(err)
			}
			got := map[string][]layerGridTab{}
			for _, card := range grid.Cards {
				if card.ID == "left" || card.ID == "right" || card.ID == "top" || card.ID == "bottom" {
					continue
				}
				tabs := []layerGridTab{}
				for _, tab := range card.Tabs {
					tab.Tab = letterOf(tab.Tab)
					tabs = append(tabs, tab)
				}
				got[card.ID] = tabs
			}
			if !reflect.DeepEqual(got, kase.Grid) {
				t.Fatalf("the tabs of core.grid are %+v, want %+v", got, kase.Grid)
			}
			layers := []layerHome{}
			for _, layer := range f.layers() {
				home, _ := layer["home"].(string)
				layers = append(layers, layerHome{Tab: letterOf(layer["tab"].(string)), Home: home})
			}
			if want := append([]layerHome{}, kase.Layers...); !reflect.DeepEqual(layers, want) {
				t.Fatalf("the layers of core.layers are %+v, want %+v", layers, want)
			}
			if kase.Stored == nil {
				return
			}
			var layout struct {
				State struct {
					Root map[string]any `json:"root"`
				} `json:"state"`
			}
			if err := json.Unmarshal([]byte(f.statusOf("core.layout")), &layout); err != nil {
				t.Fatal(err)
			}
			stored := map[string]layerStored{}
			// visit records each content card of the stored tree, wherever it sits.
			var visit func(node map[string]any)
			visit = func(node map[string]any) {
				switch {
				case node["card"] != nil:
					id := node["card"].(string)
					data, _ := node["data"].(map[string]any)
					if data == nil || id == "left" || id == "right" || id == "top" || id == "bottom" {
						return
					}
					var card layerStored
					if active, ok := data["activeId"].(string); ok {
						letter := letterOf(active)
						card.Active = &letter
					}
					for _, entry := range data["tabs"].([]any) {
						tab := entry.(map[string]any)
						_, layer := tab["layer"]
						card.Tabs = append(card.Tabs, struct {
							Tab   string `json:"tab"`
							Layer bool   `json:"layer"`
						}{letterOf(tab["id"].(string)), layer})
					}
					stored[id] = card
				case node["cut"] != nil:
					for _, kid := range node["kids"].([]any) {
						visit(kid.(map[string]any)["node"].(map[string]any))
					}
				case node["box"] != nil:
					visit(node["inner"].(map[string]any))
				}
			}
			visit(layout.State.Root)
			if !reflect.DeepEqual(stored, kase.Stored) {
				t.Fatalf("the cards of the stored layout are %+v, want %+v", stored, kase.Stored)
			}
		})
	}
}
