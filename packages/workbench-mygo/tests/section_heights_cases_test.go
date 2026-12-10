package workbench_test

import (
	"encoding/json"
	"math"
	"os"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The heights of the sections of a vertical list set are one model in every host: mygo runs the shared cases of
// docs/spec/cases/layout/section-heights.json, as the page and gpuikit run them (docs/spec/plugins.md#sections).
func TestTheSectionHeightsFollowTheSharedCases(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/layout/section-heights.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name     string  `json:"name"`
			Room     float32 `json:"room"`
			Least    float32 `json:"least"`
			Caption  float32 `json:"caption"`
			Sections []struct {
				Height  json.RawMessage `json:"height"`
				Caption bool            `json:"caption"`
			} `json:"sections"`
			Heights []float32 `json:"heights"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		sections := make([]workbench.SidebarSection, len(each.Sections))
		for i, section := range each.Sections {
			sections[i].Caption = section.Caption
			if string(section.Height) == `"fill"` {
				sections[i].Fill = true
			} else if err := json.Unmarshal(section.Height, &sections[i].Height); err != nil {
				t.Fatalf("%s: section %d: %v", each.Name, i, err)
			}
		}
		metrics := workbench.SidebarMetrics{SectionMinH: each.Least, SectionCapH: each.Caption}
		heights := workbench.SectionHeights(sections, metrics, each.Room)
		if len(heights) != len(each.Heights) {
			t.Fatalf("%s: %d heights, want %d", each.Name, len(heights), len(each.Heights))
		}
		for i, height := range heights {
			if math.Abs(float64(height-each.Heights[i])) > 1e-3 {
				t.Errorf("%s: section %d is %v, not %v", each.Name, i, height, each.Heights[i])
			}
		}
	}
}
