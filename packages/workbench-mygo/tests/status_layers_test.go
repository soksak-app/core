// The shared cases of the layer icons of the status bar (docs/spec/cases/status-layers.json, docs/spec/external-sidebars.md#layer-icons).
// layerIcons of packages/workbench/status-layers.js runs the same cases, so a case is one statement that the workbenches meet.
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

func TestTheLayerIconsMeetTheSharedCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "status-layers.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name    string                        `json:"name"`
			Layers  []workbench.StatusLayer       `json:"layers"`
			Widths  map[string]map[string]float32 `json:"widths"`
			Chips   map[string]float32            `json:"chips"`
			Gap     float32                       `json:"gap"`
			Width   float32                       `json:"width"`
			Returns json.RawMessage               `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("the case file holds no case")
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			icon := func(tab, form string) float32 {
				width, ok := kase.Widths[tab][form]
				if !ok {
					t.Fatalf("the case gives no width of the %s icon of %s", form, tab)
				}
				return width
			}
			chip := func(text string) float32 {
				width, ok := kase.Chips[text]
				if !ok {
					t.Fatalf("the case gives no width of the chip %s", text)
				}
				return width
			}
			given, err := json.Marshal(workbench.LayerIcons(kase.Layers, icon, chip, kase.Gap, kase.Width))
			if err != nil {
				t.Fatal(err)
			}
			var got, want any
			if err := json.Unmarshal(given, &got); err != nil {
				t.Fatal(err)
			}
			if err := json.Unmarshal(kase.Returns, &want); err != nil {
				t.Fatal(err)
			}
			if !reflect.DeepEqual(got, want) {
				t.Errorf("the layer icons are %s, want %s", given, kase.Returns)
			}
		})
	}
}
