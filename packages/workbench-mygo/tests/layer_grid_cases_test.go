// The shared cases of the tab of a layer as a tab of its home card in one model (docs/spec/cases/layers.json,
// docs/spec/plugins.md#layers), which the page and the gpuikit workbenches run as well.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"reflect"
	"slices"
	"strings"
	"testing"
)

// layerCases is the file of the shared cases of layers.
type layerCases struct {
	Description string `json:"description"`
	Plugins     map[string]struct {
		Presentations []string `json:"presentations"`
		Unload        bool     `json:"unload"`
	} `json:"plugins"`
	Spaces []struct {
		Space string `json:"space"`
		Tab   string `json:"tab"`
	} `json:"spaces"`
	LastCard int `json:"lastCard"`
	Start    []struct {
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
			Command  string         `json:"command"`
			Params   map[string]any `json:"params"`
			Answer   any            `json:"answer"`
			Modified string         `json:"modified"`
			Error    string         `json:"error"`
		} `json:"steps"`
		Grid         map[string][]layerGridTab `json:"grid"`
		GridLayers   []layerGridTab            `json:"gridLayers"`
		Layers       []layerHome               `json:"layers"`
		Stored       map[string]layerStored    `json:"stored"`
		StoredLayers []layerStoredTab          `json:"storedLayers"`
		Memory       map[string]bool           `json:"memory"`
	} `json:"cases"`
}

// layerGridTab is a tab of a content card of core.grid as the cases compare it.
type layerGridTab struct {
	Tab     string `json:"tab"`
	Active  bool   `json:"active"`
	Layer   bool   `json:"layer"`
	Visible bool   `json:"visible"`
	// Notice is the shown notice of the card of the tab as {kind, title}, nil without one.
	Notice *layerGridNotice `json:"notice"`
}

// layerGridNotice is the notice of a tab of core.grid as the cases compare it.
type layerGridNotice struct {
	Kind  string `json:"kind"`
	Title string `json:"title"`
}

// layerStoredTab is a stored tab as the cases compare it: whether it carries the mark of a layer.
type layerStoredTab struct {
	Tab   string `json:"tab"`
	Layer bool   `json:"layer"`
}

// layerStored is a content card of the stored form of core.layout as the cases compare it: its active tab or nil and its tabs.
type layerStored struct {
	Active *string          `json:"active"`
	Tabs   []layerStoredTab `json:"tabs"`
}

// layerHome is a layer of core.layers as the cases compare it: Home is nil for a layer without a home.
type layerHome struct {
	Tab  string  `json:"tab"`
	Home *string `json:"home"`
}

// String writes the layer with its home or null, so a failure shows the home and not its address.
func (h layerHome) String() string {
	if h.Home == nil {
		return "{" + h.Tab + " null}"
	}
	return "{" + h.Tab + " " + *h.Home + "}"
}

// sides are the window sidebars, which are no content cards of the cases.
var sides = []string{"left", "right", "top", "bottom"}

// contract: layers.every-case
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
	// A tab of a case is named by its letter, and the window names it tab-<letter six times>; a tab that the case opened is new.
	id := func(letter string) string { return "tab-" + strings.Repeat(letter, 6) }
	known, pluginOf := map[string]string{}, map[string]string{}
	for _, card := range file.Start {
		for _, tab := range card.Tabs {
			known[id(tab.Tab)] = tab.Tab
			pluginOf[tab.Tab] = tab.Plugin
		}
	}
	for _, space := range file.Spaces[1:] {
		known[id(space.Tab)] = space.Tab
	}
	letterOf := func(tab string) string {
		if letter, ok := known[tab]; ok {
			return letter
		}
		return "new"
	}
	var plugins []string
	for name, plugin := range file.Plugins {
		declared, _ := json.Marshal(plugin.Presentations)
		surface := fmt.Sprintf(`{"presentations": %s, "composition": {"kind": "view", "page": "ui/index.html"}}`, declared)
		if plugin.Unload {
			surface = fmt.Sprintf(`{"presentations": %s, "composition": {"kind": "view", "page": "ui/index.html"}, "unload": {"format": 1, "maxBytes": 4096}}`, declared)
		}
		plugins = append(plugins, fmt.Sprintf(`{"id": %q, "package": "@scope/plugin-%s", "version": "1.0.0", "folder": "/installed/plugin",
			"manifest": {"maker": "acme", "id": %q, "name": %q, "description": %q, "mark": "p", "icon": "<path d=\"M1 1h14\"/>",
			"surface": %s}}`, name, name, name, name, name, surface))
	}
	document := `{"plugins": [` + strings.Join(plugins, ",") + `]}`
	stored := func(tab, plugin string) map[string]any {
		return map[string]any{"id": id(tab), "plugin": plugin, "title": tab, "role": nil, "origin": map[string]any{"directory": nil}}
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			var kids []map[string]any
			for _, card := range file.Start {
				var tabs []map[string]any
				for _, tab := range card.Tabs {
					tabs = append(tabs, stored(tab.Tab, tab.Plugin))
				}
				node := cardNode(card.Card, tabs...)
				node["data"].(map[string]any)["activeId"] = id(card.Active)
				kids = append(kids, kidNode(1/float64(len(file.Start)), node))
			}
			first := treeSpace(file.Spaces[0].Space, cutNode("x", kids...))
			first["layout"].(map[string]any)["lastCard"] = file.LastCard
			spaces := []map[string]any{first}
			for _, space := range file.Spaces[1:] {
				spaces = append(spaces, treeSpace(space.Space, cardNode("other", stored(space.Tab, "plain"))))
			}
			project := map[string]any{"id": "prj-a", "named": 1, "title": "a", "root": "/a", "identity": "identity of /a", "color": "#ffb36b",
				"activeSpaceId": file.Spaces[0].Space, "spaces": spaces}
			host := &surfaceHost{}
			host.installed = document
			host.projects = []map[string]any{project}
			f := newTabApp(t, host, document)
			f.command("core.project.activate", map[string]string{"id": "prj-a"})
			for index, step := range kase.Steps {
				if step.Modified != "" {
					// The view of the tab reports its changes that are not saved, as the page of its plugin does.
					f.app.Emit(f.window, "view-call", map[string]any{"surface": id(step.Modified), "plugin": pluginOf[step.Modified], "generation": 1,
						"id": 100 + index, "command": "tab.modified", "params": true})
					f.settle()
					continue
				}
				params := map[string]any{}
				for key, value := range step.Params {
					if key == "tab" {
						value = id(value.(string))
					}
					params[key] = value
				}
				answer, failure := f.run(outside, step.Command, params)
				if step.Error != "" {
					if failure != step.Error {
						t.Fatalf("%s %v was refused with %q, want %q", step.Command, params, failure, step.Error)
					}
					continue
				}
				if failure != "" {
					t.Fatalf("%s %v was refused: %s", step.Command, params, failure)
				}
				// The member tab of an answer names its tab by its letter, as the steps do.
				if held, ok := answer.(map[string]any); ok {
					if tab, ok := held["tab"].(string); ok {
						named := maps.Clone(held)
						named["tab"] = letterOf(tab)
						answer = named
					}
				}
				if step.Answer != nil && !reflect.DeepEqual(answer, step.Answer) {
					t.Fatalf("%s %v answered %v, want %v", step.Command, params, answer, step.Answer)
				}
			}
			var grid struct {
				Cards []struct {
					ID   string         `json:"id"`
					Tabs []layerGridTab `json:"tabs"`
				} `json:"cards"`
				Layers []layerGridTab `json:"layers"`
			}
			if err := json.Unmarshal([]byte(f.statusOf("core.grid")), &grid); err != nil {
				t.Fatal(err)
			}
			got := map[string][]layerGridTab{}
			for _, card := range grid.Cards {
				if slices.Contains(sides, card.ID) {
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
			// The member layers of core.grid lists the tabs of the layers without a home; a status without it stays nil and fails here.
			var gridLayers []layerGridTab
			if grid.Layers != nil {
				gridLayers = []layerGridTab{}
				for _, tab := range grid.Layers {
					tab.Tab = letterOf(tab.Tab)
					gridLayers = append(gridLayers, tab)
				}
			}
			if want := append([]layerGridTab{}, kase.GridLayers...); !reflect.DeepEqual(gridLayers, want) {
				t.Fatalf("the member layers of core.grid is %+v, want %+v", gridLayers, want)
			}
			layers := []layerHome{}
			for _, layer := range f.layers() {
				var home *string
				if card, ok := layer["home"].(string); ok {
					home = &card
				}
				layers = append(layers, layerHome{Tab: letterOf(layer["tab"].(string)), Home: home})
			}
			if want := append([]layerHome{}, kase.Layers...); !reflect.DeepEqual(layers, want) {
				t.Fatalf("the layers of core.layers are %+v, want %+v", layers, want)
			}
			if kase.Memory != nil {
				var memory struct {
					Tabs []struct {
						Tab     string   `json:"tab"`
						Reasons []string `json:"reasons"`
					} `json:"tabs"`
				}
				if err := json.Unmarshal([]byte(f.statusOf("core.tab.memory")), &memory); err != nil {
					t.Fatal(err)
				}
				shown := map[string]bool{}
				for letter := range kase.Memory {
					shown[letter] = false
					for _, entry := range memory.Tabs {
						if entry.Tab == id(letter) {
							shown[letter] = slices.Contains(entry.Reasons, "shown")
						}
					}
				}
				if !reflect.DeepEqual(shown, kase.Memory) {
					t.Fatalf("the reason shown of core.tab.memory is %v, want %v", shown, kase.Memory)
				}
			}
			if kase.Stored == nil {
				return
			}
			var layout struct {
				State struct {
					Root map[string]any `json:"root"`
				} `json:"state"`
				Layers []map[string]any `json:"layers"`
			}
			if err := json.Unmarshal([]byte(f.statusOf("core.layout")), &layout); err != nil {
				t.Fatal(err)
			}
			cards := map[string]layerStored{}
			// visit records each content card of the stored tree, wherever it sits.
			var visit func(node map[string]any)
			visit = func(node map[string]any) {
				switch {
				case node["card"] != nil:
					card := node["card"].(string)
					data, _ := node["data"].(map[string]any)
					if data == nil || slices.Contains(sides, card) {
						return
					}
					// A card without tabs stores the empty list, as the case writes it.
					entry := layerStored{Tabs: []layerStoredTab{}}
					if active, ok := data["activeId"].(string); ok {
						letter := letterOf(active)
						entry.Active = &letter
					}
					for _, item := range data["tabs"].([]any) {
						tab := item.(map[string]any)
						_, layer := tab["layer"]
						entry.Tabs = append(entry.Tabs, layerStoredTab{Tab: letterOf(tab["id"].(string)), Layer: layer})
					}
					cards[card] = entry
				case node["cut"] != nil:
					for _, kid := range node["kids"].([]any) {
						visit(kid.(map[string]any)["node"].(map[string]any))
					}
				case node["box"] != nil:
					visit(node["inner"].(map[string]any))
				}
			}
			visit(layout.State.Root)
			if !reflect.DeepEqual(cards, kase.Stored) {
				t.Fatalf("the cards of the stored layout are %s, want %s", mustJSON(t, cards), mustJSON(t, kase.Stored))
			}
			// A stored layout without layers without a home does not store the member layers.
			storedLayers := []layerStoredTab{}
			for _, tab := range layout.Layers {
				_, layer := tab["layer"]
				storedLayers = append(storedLayers, layerStoredTab{Tab: letterOf(tab["id"].(string)), Layer: layer})
			}
			if want := append([]layerStoredTab{}, kase.StoredLayers...); !reflect.DeepEqual(storedLayers, want) {
				t.Fatalf("the member layers of the stored layout is %+v, want %+v", storedLayers, want)
			}
		})
	}
}
