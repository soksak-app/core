package host

// The top layer of a window (docs/spec/native-surfaces.md#top-layer), by the cases of docs/spec/cases/top-layer.json that the Rust
// host reads too.

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// topLayerCases is the file of the shared cases.
type topLayerCases struct {
	Checks []struct {
		Name  string
		Items []TopLayerItem
		Error *string
	}
	Hits []struct {
		Name  string
		Items []TopLayerItem
		Point struct{ X, Y float64 }
		Top   bool
	}
	Lifecycles []struct {
		Name     string
		Requests [][]TopLayerItem
		Exists   []bool
		Creates  []bool
	}
}

func readTopLayerCases(t *testing.T) topLayerCases {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "docs", "spec", "cases", "top-layer.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file topLayerCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Checks) == 0 || len(file.Hits) == 0 || len(file.Lifecycles) == 0 {
		t.Fatalf("the cases hold %d checks, %d hits and %d lifecycles, want some of each", len(file.Checks), len(file.Hits), len(file.Lifecycles))
	}
	return file
}

// The items of each check case are accepted or refused with the text of the case.
// contract: surfaces.top-layer.items-are-checked-before-layout
func TestTopLayerChecks(t *testing.T) {
	for _, c := range readTopLayerCases(t).Checks {
		err := checkTopLayer(c.Items)
		switch {
		case c.Error == nil && err != nil:
			t.Errorf("%s: refused with %v", c.Name, err)
		case c.Error != nil && (err == nil || err.Error() != *c.Error):
			t.Errorf("%s: got %v, want the error %q", c.Name, err, *c.Error)
		}
	}
}

// A rectangle or a radius that is not finite, which JSON cannot carry, is refused as the spec states.
// contract: surfaces.top-layer.items-are-checked-before-layout
func TestTopLayerRefusesNumbersThatAreNotFinite(t *testing.T) {
	for _, step := range []struct {
		item TopLayerItem
		want string
	}{
		{TopLayerItem{ID: "a", Rect: Rect{X: math.NaN(), W: 10, H: 10}}, `top layer item "a" geometry must contain finite numbers`},
		{TopLayerItem{ID: "a", Rect: Rect{W: math.Inf(1), H: 10}}, `top layer item "a" geometry must contain finite numbers`},
		{TopLayerItem{ID: "a", Rect: Rect{W: 10, H: 10}, Radius: math.Inf(1)}, `top layer item "a" radius +Inf is not a finite number from 0`},
	} {
		if err := checkTopLayer([]TopLayerItem{step.item}); err == nil || err.Error() != step.want {
			t.Errorf("%+v: got %v, want %q", step.item, err, step.want)
		}
	}
}

// A point goes to the top layer only inside one of its items.
// contract: surfaces.top-layer.hit-inside-items-only
func TestTopLayerHits(t *testing.T) {
	for _, c := range readTopLayerCases(t).Hits {
		if got := topLayerHit(c.Items, c.Point.X, c.Point.Y); got != c.Top {
			t.Errorf("%s: the point (%v, %v) goes to the top layer: %v, want %v", c.Name, c.Point.X, c.Point.Y, got, c.Top)
		}
	}
}

// host.hit of a point that goes to the top layer answers the workbench of the top layer, and every other point answers as without
// the top layer.
// contract: surfaces.top-layer.hit-names-the-layer
func TestTopLayerOwner(t *testing.T) {
	for _, c := range readTopLayerCases(t).Hits {
		got := topLayerOwner(c.Items, c.Point.X, c.Point.Y)
		switch {
		case c.Top && (got["kind"] != "workbench" || got["topLayer"] != true || len(got) != 2):
			t.Errorf("%s: the point (%v, %v) answers %v, want {kind: workbench, topLayer: true}", c.Name, c.Point.X, c.Point.Y, got)
		case !c.Top && got != nil:
			t.Errorf("%s: the point (%v, %v) answers %v, want the answer without the top layer", c.Name, c.Point.X, c.Point.Y, got)
		}
	}
}

// The first request that holds an item creates the top layer, and every later request keeps it.
// contract: surfaces.top-layer.created-once-and-kept
func TestTopLayerLifecycles(t *testing.T) {
	for _, c := range readTopLayerCases(t).Lifecycles {
		var state topLayerState
		for i, items := range c.Requests {
			creates := state.apply(items)
			if creates != c.Creates[i] || state.exists != c.Exists[i] {
				t.Errorf("%s: request %d creates %v and leaves the top layer existing %v, want %v and %v", c.Name, i, creates, state.exists, c.Creates[i], c.Exists[i])
			}
			if len(state.items) != len(items) {
				t.Errorf("%s: request %d leaves %d items, want %d", c.Name, i, len(state.items), len(items))
			}
		}
	}
}

// topLayerCalls records the top layer operations of the platform in their order, and answers blended with the flag it holds.
type topLayerCalls struct {
	platform.Platform
	layer   unsafe.Pointer
	blended bool
	calls   *[]string
}

func (topLayerCalls) DrawsPageTopLayer() bool { return false }

func (p topLayerCalls) CreateTopLayer(window platform.Window) (unsafe.Pointer, error) {
	*p.calls = append(*p.calls, fmt.Sprint("create ", window))
	return p.layer, nil
}

func (p topLayerCalls) SetTopLayerItems(layer unsafe.Pointer, items []platform.TopLayerItem) {
	*p.calls = append(*p.calls, fmt.Sprintf("items %v %v", layer == p.layer, items))
}

func (p topLayerCalls) TopLayerBlended(layer unsafe.Pointer) bool {
	return layer == p.layer && p.blended
}

func (p topLayerCalls) DestroyTopLayer(layer unsafe.Pointer) {
	*p.calls = append(*p.calls, fmt.Sprint("destroy ", layer == p.layer))
}

// DrawsPageTopLayer answers false: the fake makes its own layer, as gpuikit does, and no layer web view.
func (topLayerCalls) DrawsPageTopLayer() bool { return false }

// The transaction of each request of a lifecycle creates the native layer only when the request creates the top layer, gives the
// layer the items of every request once it exists, an empty list included, and the close of the window destroys it once.
// contract: surfaces.top-layer.platform-layer-follows-the-items
func TestTopLayerApply(t *testing.T) {
	previous := system
	t.Cleanup(func() { system = previous })
	layer := unsafe.Pointer(new(byte))
	for _, c := range readTopLayerCases(t).Lifecycles {
		var calls []string
		system = topLayerCalls{layer: layer, calls: &calls}
		s := &Surfaces{}
		var want []string
		for i, items := range c.Requests {
			if err := s.applyTopLayer(platform.Window(7), items); err != nil {
				t.Fatalf("%s: request %d: %v", c.Name, i, err)
			}
			if c.Creates[i] {
				want = append(want, "create 7")
			}
			if c.Exists[i] {
				want = append(want, fmt.Sprintf("items true %v", platformTopLayerItems(items)))
			}
		}
		s.closeTopLayer()
		s.closeTopLayer()
		if c.Exists[len(c.Exists)-1] {
			want = append(want, "destroy true")
		}
		if strings.Join(calls, "; ") != strings.Join(want, "; ") {
			t.Errorf("%s: calls %q, want %q", c.Name, calls, want)
		}
	}
}

// A creation that the platform refuses is the error of the transaction, and the top layer does not exist after it.
// contract: surfaces.top-layer.platform-layer-follows-the-items
func TestTopLayerApplyRefused(t *testing.T) {
	previous := system
	t.Cleanup(func() { system = previous })
	system = refusedTopLayer{}
	s := &Surfaces{}
	item := TopLayerItem{ID: "dialog", Rect: Rect{W: 10, H: 10}}
	err := s.applyTopLayer(platform.Window(7), []TopLayerItem{item})
	if err == nil || err.Error() != "top layer: the platform draws no native top layer" {
		t.Fatalf("got %v, want the refusal of the platform", err)
	}
	if status := s.topLayerStatus(); status != nil {
		t.Fatalf("the status states %+v after a refused creation, want null", status)
	}
}

// refusedTopLayer refuses the creation of the top layer as a platform without its layer does.
type refusedTopLayer struct{ platform.Platform }

func (refusedTopLayer) DrawsPageTopLayer() bool { return false }

func (refusedTopLayer) CreateTopLayer(platform.Window) (unsafe.Pointer, error) {
	return nil, fmt.Errorf("the platform draws no native top layer")
}

// DrawsPageTopLayer answers false, so the creation goes to CreateTopLayer.
func (refusedTopLayer) DrawsPageTopLayer() bool { return false }

// The status of a window states null before the top layer exists, and then the items of the last applied request and whether the
// platform shows the alpha of the layer.
// contract: surfaces.top-layer.status-states-the-layer
func TestTopLayerStatus(t *testing.T) {
	previous := system
	t.Cleanup(func() { system = previous })
	var calls []string
	layer := unsafe.Pointer(new(byte))
	system = topLayerCalls{layer: layer, blended: true, calls: &calls}
	s := &Surfaces{}
	if text, _ := json.Marshal(s.topLayerStatus()); string(text) != "null" {
		t.Fatalf("the status before the top layer = %s, want null", text)
	}
	item := TopLayerItem{ID: "dialog", Rect: Rect{X: 1, Y: 2, W: 30, H: 40}, Radius: 8}
	for _, step := range []struct {
		items []TopLayerItem
		want  string
	}{
		{[]TopLayerItem{item}, `{"items":[{"id":"dialog","rect":{"x":1,"y":2,"w":30,"h":40},"radius":8}],"blended":true}`},
		{nil, `{"items":[],"blended":true}`},
	} {
		if err := s.applyTopLayer(platform.Window(7), step.items); err != nil {
			t.Fatal(err)
		}
		if text, _ := json.Marshal(s.topLayerStatus()); string(text) != step.want {
			t.Errorf("the status = %s, want %s", text, step.want)
		}
	}
}

// The platform takes only the items that take input, the input area of the layer, and the status states every item with the input
// false of an item of no input (docs/spec/native-surfaces.md#top-layer).
// contract: surfaces.top-layer.platform-layer-follows-the-items
func TestTopLayerGivesThePlatformTheInputArea(t *testing.T) {
	previous := system
	t.Cleanup(func() { system = previous })
	var calls []string
	layer := unsafe.Pointer(new(byte))
	system = topLayerCalls{layer: layer, blended: true, calls: &calls}
	s := &Surfaces{}
	no := false
	items := []TopLayerItem{
		{ID: "menu", Rect: Rect{X: 1, Y: 2, W: 30, H: 40}, Radius: 4},
		{ID: "drop", Rect: Rect{X: 50, Y: 60, W: 70, H: 80}, Radius: 8, Input: &no},
	}
	if err := s.applyTopLayer(platform.Window(7), items); err != nil {
		t.Fatal(err)
	}
	want := []string{"create 7", fmt.Sprintf("items true %v", []platform.TopLayerItem{{X: 1, Y: 2, W: 30, H: 40, Radius: 4}})}
	if strings.Join(calls, "; ") != strings.Join(want, "; ") {
		t.Errorf("calls %q, want %q", calls, want)
	}
	text, _ := json.Marshal(s.topLayerStatus())
	if got := `{"items":[{"id":"menu","rect":{"x":1,"y":2,"w":30,"h":40},"radius":4},{"id":"drop","rect":{"x":50,"y":60,"w":70,"h":80},"radius":8,"input":false}],"blended":true}`; string(text) != got {
		t.Errorf("the status = %s, want %s", text, got)
	}
}

// ownTopLayer is a frontend that states its own top layer, as the mygo workbench does.
type ownTopLayer struct {
	Frontend
	layer *WindowTopLayer
}

func (f ownTopLayer) TopLayer() *WindowTopLayer { return f.layer }

// The status of a window whose frontend states its own top layer states that top layer, and not the host's.
// contract: surfaces.top-layer.status-of-the-workbench
func TestTopLayerStatusOfTheWorkbench(t *testing.T) {
	own := &WindowTopLayer{Items: []TopLayerItem{{ID: "cover 0.0", Rect: Rect{W: 5, H: 6}}}, Blended: true}
	s := &Surfaces{window: ownTopLayer{layer: own}}
	if got := s.topLayerStatus(); got != own {
		t.Fatalf("the status states %+v, want the top layer of the workbench %+v", got, own)
	}
	s = &Surfaces{window: ownTopLayer{}}
	if got := s.topLayerStatus(); got != nil {
		t.Fatalf("the status states %+v before the workbench has a top layer, want null", got)
	}
}
