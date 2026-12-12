// The shared cases of the overflow of the layer buttons of the status bar (docs/spec/cases/layer-overflow.json,
// docs/spec/plugins.md#layers, Status bar overflow): OverflowLayers gives the drawn items for the room of the bar, as the page and gpuikit
// do.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// contract: layer-overflow.every-case
func TestLayerOverflowCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "layer-overflow.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name    string                       `json:"name"`
			Room    float64                      `json:"room"`
			Gap     float64                      `json:"gap"`
			Fold    float64                      `json:"fold"`
			Lump    float64                      `json:"lump"`
			Layers  []workbench.OverflowLayer    `json:"layers"`
			Returns []map[string]json.RawMessage `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			items := workbench.OverflowLayers(kase.Layers, kase.Room, kase.Gap, kase.Fold, kase.Lump)
			got := []map[string]any{}
			for _, item := range items {
				switch {
				case item.Lump != nil:
					got = append(got, map[string]any{"lump": item.Lump, "attention": item.Attention})
				case item.Fold != nil:
					got = append(got, map[string]any{"fold": item.Fold})
				default:
					got = append(got, map[string]any{"tab": item.Tab, "form": item.Form})
				}
			}
			if !sameJSON(t, mustJSON(t, got), mustJSON(t, kase.Returns)) {
				t.Errorf("the layers overflow into %s, want %s", mustJSON(t, got), mustJSON(t, kase.Returns))
			}
		})
	}
}
