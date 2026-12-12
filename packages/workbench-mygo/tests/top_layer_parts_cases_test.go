package workbench_test

// The shared cases of the parts above the native views (docs/spec/cases/top-layer-parts.json, docs/spec/native-surfaces.md#top-layer):
// the mygo workbench draws an open part over the native view of a card, so the view does not take the pointer inside the part. A part
// lies above when the view of the card takes the pointer at a point of the part without the part and does not with it.

import (
	"encoding/json"
	"errors"
	"os"
	"slices"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// topLayerPartsCases is the file of the shared cases.
type topLayerPartsCases struct {
	Cases []struct {
		Name  string   `json:"name"`
		Open  []string `json:"open"`
		Above []string `json:"above"`
	} `json:"cases"`
}

// layerPorts are the tab ports of a window whose layer operations run, as the tab overlay window gives them.
func layerPorts(stored *surfaceHost) {
	timers := &clock{}
	stored.tabs = func(shell *workbench.Shell) workbench.TabPorts {
		return workbench.TabPorts{
			Plugins:        func() []workbench.ShellPlugin { return nil },
			Surfaces:       workbench.SurfacesOf(shell),
			Enabled:        func() bool { return false },
			Delay:          func() int { return 120 },
			PluginSettings: func(string) map[string]any { return nil },
			Commit:         func(answer func(error)) { answer(nil) },
			Emit:           func(string, string, map[string]any) {},
			Now:            func() int64 { return timers.now },
			After:          timers.after,
		}
	}
}

// oneViewCard is the test environment without window sidebars whose one card fills the plane and shows the view of textprobe, with
// the tab of boxprobe behind it, so every part of the window lies over that view.
func oneViewCard(t *testing.T) []byte {
	t.Helper()
	var read map[string]any
	if err := json.Unmarshal(withoutSidebars(t, environment(t)), &read); err != nil {
		t.Fatal(err)
	}
	read["workspace"] = map[string]any{"focus": "textprobe", "grid": map[string]any{"root": map[string]any{"card": "textprobe", "tabs": []any{
		map[string]any{"plugin": "textprobe", "title": "터미널"},
		map[string]any{"plugin": "boxprobe", "title": "상자"},
	}}}}
	text, err := json.Marshal(read)
	if err != nil {
		t.Fatal(err)
	}
	return text
}

// slotsOf returns the boxes of the surface slots of the element tree but the slot skip.
func slotsOf(nodes []ui.ElementNode, skip string) []ui.Rect {
	var out []ui.Rect
	for _, node := range nodes {
		if slot, ok := node.Key.(workbench.SurfaceSlot); ok && slot.ID != skip {
			out = append(out, node.Bounds)
		}
		out = append(out, slotsOf(node.Children, skip)...)
	}
	return out
}

// slotOf returns the box of the surface slot id in the element tree, and whether the tree holds it.
func slotOf(nodes []ui.ElementNode, id string) (ui.Rect, bool) {
	for _, node := range nodes {
		if slot, ok := node.Key.(workbench.SurfaceSlot); ok && slot.ID == id {
			return node.Bounds, true
		}
		if box, ok := slotOf(node.Children, id); ok {
			return box, true
		}
	}
	return ui.Rect{}, false
}

// overlap is the common box of a and b, empty when they do not meet.
func overlap(a, b ui.Rect) ui.Rect {
	x0, y0 := max(a.X, b.X), max(a.Y, b.Y)
	x1, y1 := min(a.X+a.W, b.X+b.W), min(a.Y+a.H, b.Y+b.H)
	if x1 <= x0 || y1 <= y0 {
		return ui.Rect{}
	}
	return ui.Rect{X: x0, Y: y0, W: x1 - x0, H: y1 - y0}
}

// contract: surfaces.top-layer.parts-above-the-native-views
func TestThePartsOfEachSharedCaseLieAboveTheNativeViews(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/top-layer-parts.json")
	if err != nil {
		t.Fatal(err)
	}
	var file topLayerPartsCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("top-layer-parts.json: %v", err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("top-layer-parts.json holds no case")
	}
	const failure = "the probe of the parts above the native views"
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			stored := &surfaceHost{window: workbench.WindowView{Visible: true, Scale: 2, Width: 1200, Height: 800}}
			stored.environment = oneViewCard(t)
			layerPorts(stored)
			w := newServiceWindowOf(t, stored, specPresentedDocument(t, t.TempDir(), `["tab", "layer"]`))
			f := w.f
			stored.elements, stored.ownViews = true, true
			f.tester.SetScale(float32(stored.window.Scale))
			f.settle()
			// A part records its error on purpose, so the frames run without the check of settle that refuses a recorded error.
			frames := func() {
				f.pending.drain(t)
				f.tester.Frame()
				f.pending.drain(t)
				f.tester.Frame()
			}
			layer := pluginTab(t, f, "boxprobe")
			boxes := map[string]func() (ui.Rect, bool){}
			for _, part := range c.Open {
				switch part {
				case "picker":
					if err := f.runQuiet("core.card.menu", map[string]any{"card": "textprobe", "menu": "add"}); err != nil {
						t.Fatalf("core.card.menu: %v", err)
					}
					boxes[part] = func() (ui.Rect, bool) {
						node, ok := keyed(f.tester.ElementTree(), "core.picker.layer", "")
						return node.Bounds, ok
					}
				case "toast":
					f.shell.StartFailed(errors.New(failure))
					boxes[part] = func() (ui.Rect, bool) {
						node, ok := keyed(f.tester.ElementTree(), "core.notices.close", f.noticeFor(failure))
						return node.Bounds, ok
					}
				case "notices":
					if err := f.runQuiet("core.notices.toggle", nil); err != nil {
						t.Fatalf("core.notices.toggle: %v", err)
					}
					boxes[part] = func() (ui.Rect, bool) {
						node, ok := keyed(f.tester.ElementTree(), "core.notices.panel", "")
						return node.Bounds, ok
					}
				case "specLayer", "hiddenSpecLayer":
					if err := f.runQuiet("core.layer.place", map[string]any{"tab": layer}); err != nil {
						t.Fatalf("core.layer.place: %v", err)
					}
					if part == "hiddenSpecLayer" {
						if err := f.runQuiet("core.layer.hide", map[string]any{"tab": layer}); err != nil {
							t.Fatalf("core.layer.hide: %v", err)
						}
					}
					boxes[part] = func() (ui.Rect, bool) { return slotOf(f.tester.ElementTree(), layer) }
				default:
					t.Fatalf("mygo has no part %s", part)
				}
				frames()
			}
			lifted := []string{}
			for _, part := range c.Open {
				box, drawn := boxes[part]()
				if !drawn {
					continue
				}
				// The part is judged over a native view that it meets: a slot whose view takes the pointer beside the part.
				met := false
				for _, slot := range slotsOf(f.tester.ElementTree(), layer) {
					common := overlap(box, slot)
					if common.W == 0 || f.tester.WebViewAt(slot.X+1, slot.Y+1) == nil && f.tester.WebViewAt(slot.X+slot.W-1, slot.Y+slot.H-1) == nil {
						continue
					}
					met = true
					if f.tester.WebViewAt(common.X+common.W/2, common.Y+common.H/2) == nil {
						lifted = append(lifted, kindOfPart(part))
					}
					break
				}
				if !met {
					t.Fatalf("the part %s %+v meets no native view", part, box)
				}
			}
			slices.Sort(lifted)
			lifted = slices.Compact(lifted)
			want := slices.Clone(c.Above)
			slices.Sort(want)
			if !slices.Equal(lifted, want) {
				t.Fatalf("the parts above the native views are %v, want %v", lifted, want)
			}
		})
	}
}

// kindOfPart is the kind that a part lifts as: a hidden layer that is drawn would lift as a layer.
func kindOfPart(part string) string {
	if part == "hiddenSpecLayer" {
		return "specLayer"
	}
	return part
}
