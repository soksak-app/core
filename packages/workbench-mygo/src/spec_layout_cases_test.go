package workbench

import (
	"encoding/json"
	"fmt"
	"os"
	"testing"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The mygo replay of the shared placement cases of a spec surface (docs/spec/cases/spec-layout.json, F2183): each case is seated in the
// slot of a tab, as surfaces.go seats a spec surface, and each named node must stand at the rect of its case within the tolerance. The
// page and gpuikit replay the same file.

type specLayoutCases struct {
	Tolerance float32 `json:"tolerance"`
	Cases     []struct {
		Name string          `json:"name"`
		Size struct{ W, H float32 } `json:"size"`
		Spec json.RawMessage `json:"spec"`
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
			tester.Frame()
			tester.Frame()
			rects := map[string]ui.Rect{}
			specLayoutRects(tester.ElementTree(), slot, rects)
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
