package workbench

import (
	"encoding/json"
	"os"
	"testing"
)

// The mygo solver of the places of a spec surface against its shared cases (docs/spec/cases/spec-layout-solver.json, F2183): each case
// gives its rects exactly, as the page and gpuikit solvers give them.
func TestSpecLayoutSolverCases(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/spec-layout-solver.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name    string                           `json:"name"`
			Seat    struct{ W, H float64 }           `json:"seat"`
			Measure map[string]struct{ W, H float64 } `json:"measure"`
			Tree    SpecLayoutNode                       `json:"tree"`
			Rects   map[string]map[string]float64    `json:"rects"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			rects := SolveSpecLayout(&each.Tree, each.Seat.W, each.Seat.H, func(node *SpecLayoutNode, _ float64) (float64, float64) {
				size := each.Measure[node.ID]
				return size.W, size.H
			})
			for id, want := range each.Rects {
				got, ok := rects[id]
				if !ok {
					t.Errorf("%s is not placed", id)
					continue
				}
				value := map[string]float64{"x": got.X, "y": got.Y, "w": got.W, "h": got.H, "content": got.Content}
				for key, expected := range want {
					if value[key] != expected {
						t.Errorf("%s %s = %v, want %v", id, key, value[key], expected)
					}
				}
			}
		})
	}
}
