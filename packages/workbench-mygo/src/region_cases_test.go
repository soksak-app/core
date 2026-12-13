package workbench

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The mygo replay of the shared cases of the workbench regions (docs/spec/cases/regions, F2190): the renderer of mygo resolves the region
// tree of docs/spec/regions against the state of the case, and the layout engine gives each drawn node the rect of the case exactly. The
// case gives the boxes of the leaves, so the test compares the tree and the placement and no font. This test spawns cargo.

type regionCases struct {
	Region  string             `json:"region"`
	Lengths map[string]float32 `json:"lengths"`
	Cases   []struct {
		Name    string                `json:"name"`
		State   json.RawMessage       `json:"state"`
		Seat    json.RawMessage       `json:"seat"`
		Measure map[string][2]float32 `json:"measure"`
		Heights map[string][2]float32 `json:"heights"`
		Rects   map[string]struct{ X, Y, W, H float32 }
		Items   map[string]string `json:"items"`
	} `json:"cases"`
}

// regionNodes are the drawn nodes as the engine takes them: a kind that is a leaf of the engine holds no child.
func regionNodes(t *testing.T, kinds specLayoutKinds, nodes []SpecDrawn, items map[string]string) []specLayoutDrawn {
	t.Helper()
	out := []specLayoutDrawn{}
	for _, node := range nodes {
		holder, known := kinds.holder[node.Kind]
		if !known {
			t.Fatalf("the engine has no kind %s", node.Kind)
		}
		items[node.Path] = node.Item
		children := regionNodes(t, kinds, node.Children, items)
		if !holder {
			children = []specLayoutDrawn{}
		}
		out = append(out, specLayoutDrawn{Kind: node.Kind, Path: node.Path, Props: specLayoutProps(node), Children: children})
	}
	return out
}

func TestEachRegionCaseStandsAtItsRects(t *testing.T) {
	ctx := context.Background()
	engine, err := NewLayoutEngine(ctx, layoutWasm(t))
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Close(ctx)
	table, err := engine.Kinds(ctx)
	if err != nil {
		t.Fatal(err)
	}
	kinds, err := readSpecLayoutKinds(table)
	if err != nil {
		t.Fatal(err)
	}
	files, err := filepath.Glob("../../../docs/spec/cases/regions/*.json")
	if err != nil || len(files) == 0 {
		t.Fatalf("docs/spec/cases/regions holds no case: %v", err)
	}
	for _, path := range files {
		data, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		var file regionCases
		if err := json.Unmarshal(data, &file); err != nil {
			t.Fatal(err)
		}
		spec, err := os.ReadFile("../../../docs/spec/regions/" + file.Region + ".json")
		if err != nil {
			t.Fatal(err)
		}
		for _, each := range file.Cases {
			t.Run(file.Region+": "+each.Name, func(t *testing.T) {
				surface, err := NewSpecSurface("core", file.Region, spec, sok.DefaultUICaps)
				if err != nil {
					t.Fatal(err)
				}
				state, err := json.Marshal(map[string]any{"surface": file.Region, "revision": 1, "state": each.State, "lists": map[string]any{}})
				if err != nil {
					t.Fatal(err)
				}
				surface.Offer("ui.state", state, func(_ SpecReply, err error) {
					if err != nil {
						t.Error(err)
					}
				})
				surface.Frame()
				items := map[string]string{}
				drawn := regionNodes(t, kinds, surface.Tree(), items)
				answer, err := engine.Solve(ctx, map[string]any{"drawn": drawn, "seat": each.Seat, "lengths": file.Lengths, "measure": each.Measure, "heights": each.Heights})
				if err != nil || answer.Error != "" {
					t.Fatalf("the engine refuses the region: %v %s", err, answer.Error)
				}
				if len(answer.Ask) > 0 {
					t.Errorf("the case gives no height of %v", answer.Ask)
				}
				for path, want := range each.Rects {
					got, ok := answer.Rects[path]
					if !ok {
						t.Errorf("%s has no rect", path)
					} else if got.X != want.X || got.Y != want.Y || got.W != want.W || got.H != want.H {
						t.Errorf("%s stands at %v %v %v %v, want %+v", path, got.X, got.Y, got.W, got.H, want)
					}
				}
				for path, want := range each.Items {
					if got, ok := items[path]; !ok || got != want {
						t.Errorf("%s names the row %q (drawn %v), want %q", path, got, ok, want)
					}
				}
			})
		}
	}
}
