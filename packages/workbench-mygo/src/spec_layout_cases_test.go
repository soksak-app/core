package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"sort"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The mygo replay of the shared placement cases of a spec surface (docs/spec/cases/spec-layout.json, F2183): each case is seated in the
// slot of a tab, as surfaces.go seats a spec surface; the layout engine places the drawn tree (spec_place.go), and each named node must
// stand at the rect of its case within the tolerance. The page and gpuikit replay the same file. This test spawns cargo.

type specLayoutCases struct {
	Tolerance float32 `json:"tolerance"`
	Cases     []struct {
		Name  string                                `json:"name"`
		Size  struct{ W, H float32 }                `json:"size"`
		Spec  json.RawMessage                       `json:"spec"`
		Rects map[string]map[string]json.RawMessage `json:"rects"`
	} `json:"cases"`
}

// specLayoutKey is the key of the rect r: x, y, w, h, right, bottom or centerX.
func specLayoutKey(r ui.Rect, key string) (float32, error) {
	switch key {
	case "x":
		return r.X, nil
	case "y":
		return r.Y, nil
	case "w":
		return r.W, nil
	case "h":
		return r.H, nil
	case "right":
		return r.X + r.W, nil
	case "bottom":
		return r.Y + r.H, nil
	case "centerX":
		return r.X + r.W/2, nil
	}
	return 0, fmt.Errorf("no rect key %s", key)
}

// specLayoutRects are the bounds of each named element of the tree, relative to the slot at origin.
func specLayoutRects(nodes []ui.ElementNode, origin ui.Rect, out map[string]ui.Rect) {
	for _, node := range nodes {
		if named, ok := node.Key.(Exposed); ok && named.Name != "" {
			if _, seen := out[named.Name]; !seen {
				b := node.Bounds
				out[named.Name] = ui.Rect{X: b.X - origin.X, Y: b.Y - origin.Y, W: b.W, H: b.H}
			}
		}
		specLayoutRects(node.Children, origin, out)
	}
}

// TestSpecLayoutLengthsAreThoseOfTheCases wants the length of each token of the kinds table on mygo to be the number of the shared drawn
// cases, which the page and gpuikit give too.
func TestSpecLayoutLengthsAreThoseOfTheCases(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/spec-layout-drawn.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Lengths map[string]float32 `json:"lengths"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	s := narrowShell(t)
	s.options.Layout = layoutWasm(t)
	_, kinds := s.newSpecLayout()
	if len(kinds.tokens) == 0 {
		t.Fatal("the kinds table names no token")
	}
	got := s.specLayoutLengths(kinds.tokens)
	for _, name := range kinds.tokens {
		value, ok := got[name]
		if want := file.Lengths[name]; !ok || value != want {
			t.Errorf("%s is %v (given %v), want %v", name, value, ok, want)
		}
	}
}

func TestSpecLayoutCases(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/spec-layout.json")
	if err != nil {
		t.Fatal(err)
	}
	var file specLayoutCases
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			s := narrowShell(t)
			// The layout engine places the drawn tree, as the app gives it the staged module (docs/spec/spec-layout.md#placement).
			s.options.Layout = layoutWasm(t)
			s.binder = NewBinder(NewRegistry(s.options.Declared), nil)
			s.binder.Route(probeRoute{})
			surface, err := NewSpecSurface("probe", "tab-1", each.Spec, sok.DefaultUICaps)
			if err != nil {
				t.Fatal(err)
			}
			surface.Offer("ui.state", json.RawMessage(`{"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}`), func(SpecReply, error) {})
			surface.Frame()
			host := s.specs()
			host.surfaces["tab-1"] = surface
			var slot ui.Rect
			tester := ui.NewTester(func(c *ui.Context) {
				ui.Box(c).Size(each.Size.W, each.Size.H).AfterLayout(func(r ui.Rect) { slot = r }).Children(func() {
					surfaceSlot(c, "tab-1", func() { s.drawSpec(c, "tab-1") })
				})
			}, int(each.Size.W)+40, int(each.Size.H)+40)
			// The first frame gives the root its seat, the second places the tree at the rects of the engine in it.
			tester.Frame()
			tester.Frame()
			tester.Frame()
			if s.spec.layout == nil {
				t.Fatal("the spec host runs no layout engine")
			}
			rects := map[string]ui.Rect{}
			specLayoutRects(tester.ElementTree(), slot, rects)
			// Each drawn node stands at the rect that the engine gave it, exactly: the engine is the only geometry of a spec node. The
			// root of the surface is the seat, at the slot.
			placement := s.spec.placements["tab-1"]
			if placement == nil || len(placement.answer.Rects) == 0 {
				t.Fatal("the engine placed no node")
			}
			// The boxes are those that the last frame laid out, which the draw of the frame after it reads; the tester draws one more
			// frame so the last placement is laid out.
			tester.Frame()
			placed, drawn := placement.answer.Rects, placement.drawn
			specLayoutStatus(t, s)
			for path, box := range drawn {
				want, ok := placed[path]
				if !ok {
					t.Errorf("%s (%s) is drawn but not placed by the engine", path, box.kind)
					continue
				}
				if got := box.rect; got.X != want.X || got.Y != want.Y || got.W != want.W || got.H != want.H {
					t.Errorf("%s (%s) stands at %v %v %v %v, the engine gives %v %v %v %v", path, box.kind, got.X, got.Y, got.W, got.H, want.X, want.Y, want.W, want.H)
				}
			}
			// The rects of each case, and the drawn box of each, go to build/spec-layout/mygo-<case>.txt, which git ignores, for the
			// comparison with the page; a failure logs them.
			specLayoutWrite(t, each.Name, placed, drawn)
			if t.Failed() {
				t.Logf("engine rects %v", specLayoutDump(placed))
			}
			defer func() {
				if t.Failed() {
					t.Logf("slot %+v rects %+v", slot, rects)
				}
			}()
			for name, want := range each.Rects {
				got, ok := rects[name]
				if !ok {
					t.Errorf("%s is not drawn", name)
					continue
				}
				for key, raw := range want {
					var expected float32
					if err := json.Unmarshal(raw, &expected); err != nil {
						var ref struct {
							Node string  `json:"node"`
							Key  string  `json:"key"`
							Plus float32 `json:"plus"`
						}
						if err := json.Unmarshal(raw, &ref); err != nil {
							t.Fatal(err)
						}
						other, ok := rects[ref.Node]
						if !ok {
							t.Errorf("%s %s: %s is not drawn", name, key, ref.Node)
							continue
						}
						base, err := specLayoutKey(other, ref.Key)
						if err != nil {
							t.Fatal(err)
						}
						expected = base + ref.Plus
					}
					value, err := specLayoutKey(got, key)
					if err != nil {
						t.Fatal(err)
					}
					if d := value - expected; d > file.Tolerance || d < -file.Tolerance {
						t.Errorf("%s %s = %v, want %v (rect %+v)", name, key, value, expected, got)
					}
				}
			}
		})
	}
}

// specLayoutDump is the rects of the engine in the order of their paths, as path x y w h.
func specLayoutDump(rects map[string]LayoutEngineRect) string {
	paths := make([]string, 0, len(rects))
	for path := range rects {
		paths = append(paths, path)
	}
	sort.Strings(paths)
	out := ""
	for _, path := range paths {
		r := rects[path]
		out += fmt.Sprintf("\n  %q %v %v %v %v", path, r.X, r.Y, r.W, r.H)
	}
	return out
}

// specLayoutWrite writes the rect of the engine and the drawn box of each placed path of the case name to build/spec-layout.
func specLayoutWrite(t *testing.T, name string, rects map[string]LayoutEngineRect, drawn map[string]specDrawnBox) {
	t.Helper()
	paths := make([]string, 0, len(rects))
	for path := range rects {
		paths = append(paths, path)
	}
	sort.Strings(paths)
	out := ""
	for _, path := range paths {
		r := rects[path]
		line := fmt.Sprintf("%q engine %v %v %v %v", path, r.X, r.Y, r.W, r.H)
		if box, ok := drawn[path]; ok {
			b := box.rect
			line += fmt.Sprintf(" mygo %v %v %v %v %s", b.X, b.Y, b.W, b.H, box.kind)
		}
		out += line + "\n"
	}
	folder := "../../../build/spec-layout"
	if err := os.MkdirAll(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	file := strings.NewReplacer(" ", "-", ":", "", "/", "-").Replace(name)
	if err := os.WriteFile(folder+"/mygo-"+file+".txt", []byte(out), 0o644); err != nil {
		t.Fatal(err)
	}
}

// specLayoutStatus checks that core.ui.layout gives the placement of tab-1, and that the engine answers its input the same again.
func specLayoutStatus(t *testing.T, s *Shell) {
	t.Helper()
	data, err := json.Marshal(s.specLayoutState())
	if err != nil {
		t.Fatal(err)
	}
	var state struct {
		Surfaces []struct {
			Surface string                `json:"surface"`
			Input   json.RawMessage       `json:"input"`
			Answer  LayoutAnswer          `json:"answer"`
			Drawn   map[string][4]float32 `json:"drawn"`
		} `json:"surfaces"`
	}
	if err := json.Unmarshal(data, &state); err != nil {
		t.Fatal(err)
	}
	if len(state.Surfaces) != 1 || state.Surfaces[0].Surface != "tab-1" || len(state.Surfaces[0].Drawn) == 0 {
		t.Fatalf("core.ui.layout is %s", data)
	}
	again, err := s.spec.layout.Solve(context.Background(), state.Surfaces[0].Input)
	if err != nil || again.Error != "" || !reflect.DeepEqual(again.Rects, state.Surfaces[0].Answer.Rects) {
		t.Errorf("the engine answers the recorded input with %v %s %v, the status gives %v", err, again.Error, again.Rects, state.Surfaces[0].Answer.Rects)
	}
}
