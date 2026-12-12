// The shared cases of the folding of the layers of the status bar (docs/spec/cases/layer-status.json, docs/spec/plugins.md#layers):
// FoldLayers gives the layers that keep a button of their own and the waiting rooms of the idle layers, as the page and gpuikit do.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// contract: layer-status.every-case
func TestLayerStatusCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "layer-status.json"))
	if err != nil {
		t.Fatal(err)
	}
	type room struct {
		Room *string  `json:"room"`
		Tabs []string `json:"tabs"`
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name    string                    `json:"name"`
			Layers  []workbench.FoldableLayer `json:"layers"`
			Returns struct {
				Layers []string `json:"layers"`
				Rooms  []room   `json:"rooms"`
			} `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			layers, rooms := workbench.FoldLayers(kase.Layers)
			gotLayers := []string{}
			for _, layer := range layers {
				gotLayers = append(gotLayers, layer.Tab)
			}
			gotRooms := []room{}
			for _, folded := range rooms {
				tabs := []string{}
				for _, layer := range folded.Layers {
					tabs = append(tabs, layer.Tab)
				}
				gotRooms = append(gotRooms, room{Room: folded.Room, Tabs: tabs})
			}
			if !reflect.DeepEqual(gotLayers, kase.Returns.Layers) || !reflect.DeepEqual(mustJSON(t, gotRooms), mustJSON(t, kase.Returns.Rooms)) {
				t.Errorf("the layers fold into %v and %s, want %v and %s", gotLayers, mustJSON(t, gotRooms), kase.Returns.Layers, mustJSON(t, kase.Returns.Rooms))
			}
		})
	}
}
