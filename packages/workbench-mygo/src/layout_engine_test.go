package workbench

import (
	"context"
	"encoding/json"
	"math"
	"os"
	"testing"
)

// The layout engine built for wasm32, run by wazero in mygo (packages/layout, docs/spec/spec-layout.md, F2183), against the shared solver
// cases: each case gives the same f32 rects as the native crate and the page give them, exactly. The module is built by
// make build-layout-wasm into build/layout; the test fails without it.
func TestTheWasmLayoutEngineGivesTheRectsOfEachSolverCase(t *testing.T) {
	wasm, err := os.ReadFile("../../../build/layout/soksak_layout.wasm")
	if err != nil {
		t.Fatalf("build/layout/soksak_layout.wasm is not built (make build-layout-wasm): %v", err)
	}
	ctx := context.Background()
	engine, err := NewLayoutEngine(ctx, wasm)
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Close(ctx)
	data, err := os.ReadFile("../../../docs/spec/cases/spec-layout-solver.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name    string                            `json:"name"`
			Seat    json.RawMessage                   `json:"seat"`
			Measure map[string]struct{ W, H float64 } `json:"measure"`
			Tree    json.RawMessage                   `json:"tree"`
			Rects   map[string]map[string]float64     `json:"rects"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		measure := map[string][2]float64{}
		for id, size := range each.Measure {
			measure[id] = [2]float64{size.W, size.H}
		}
		answer, err := engine.Solve(ctx, map[string]any{"tree": each.Tree, "seat": each.Seat, "measure": measure})
		if err != nil || answer.Error != "" {
			t.Errorf("%s: %v %s", each.Name, err, answer.Error)
			continue
		}
		for id, want := range each.Rects {
			rect, ok := answer.Rects[id]
			if !ok {
				t.Errorf("%s: %s is not placed", each.Name, id)
				continue
			}
			got := map[string]float32{"x": rect.X, "y": rect.Y, "w": rect.W, "h": rect.H, "content": rect.Content}
			for key, value := range want {
				if math.Float32bits(got[key]) != math.Float32bits(float32(value)) {
					t.Errorf("%s: %s %s = %v, want %v", each.Name, id, key, got[key], value)
				}
			}
		}
	}
}
