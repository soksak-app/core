package workbench

import (
	"context"
	"encoding/json"
	"maps"
	"math"
	"os"
	"os/exec"
	"strings"
	"testing"
)

// layoutWasm builds the module of the layout engine with cargo (scripts/layout-wasm.mjs), which builds nothing when it is current, and
// returns its bytes, so a clean checkout passes.
func layoutWasm(t *testing.T) []byte {
	t.Helper()
	out, err := exec.Command("node", "../../../scripts/layout-wasm.mjs").Output()
	if err != nil {
		t.Fatalf("scripts/layout-wasm.mjs: %v", err)
	}
	wasm, err := os.ReadFile(strings.TrimSpace(string(out)))
	if err != nil {
		t.Fatal(err)
	}
	return wasm
}

// The layout engine built for wasm32, run by wazero in mygo (packages/layout, docs/spec/spec-layout.md, F2183), against the shared solver
// cases: each case gives the same f32 rects as the native crate and the page give them, exactly.
func TestTheWasmLayoutEngineGivesTheRectsOfEachSolverCase(t *testing.T) {
	wasm := layoutWasm(t)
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

// The drawn cases (docs/spec/cases/spec-layout-drawn.json) through the module in mygo: the drawn tree of a host, its lengths and leaf
// boxes give the same f32 rects as the native crate gives them, exactly.
func TestTheWasmLayoutEnginePlacesTheDrawnTreeOfEachDrawnCase(t *testing.T) {
	wasm := layoutWasm(t)
	ctx := context.Background()
	engine, err := NewLayoutEngine(ctx, wasm)
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Close(ctx)
	data, err := os.ReadFile("../../../docs/spec/cases/spec-layout-drawn.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Lengths json.RawMessage `json:"lengths"`
		Cases   []struct {
			Name    string                        `json:"name"`
			Seat    json.RawMessage               `json:"seat"`
			Measure json.RawMessage               `json:"measure"`
			Heights map[string][2]float32         `json:"heights"`
			Ask     map[string]float32            `json:"ask"`
			Drawn   json.RawMessage               `json:"drawn"`
			Rects   map[string]map[string]float64 `json:"rects"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		if each.Heights == nil {
			// A case of no heights gives none.
			each.Heights = map[string][2]float32{}
		}
		answer, err := engine.Solve(ctx, map[string]any{"drawn": each.Drawn, "seat": each.Seat, "lengths": file.Lengths, "measure": each.Measure, "heights": each.Heights})
		if err != nil || answer.Error != "" {
			t.Errorf("%s: %v %s", each.Name, err, answer.Error)
			continue
		}
		// A case that names the leaves the engine asks for wants those alone.
		if each.Ask != nil && !maps.Equal(answer.Ask, each.Ask) {
			t.Errorf("%s: asks %v, want %v", each.Name, answer.Ask, each.Ask)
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
