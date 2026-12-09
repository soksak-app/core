package host

// The top layer of a window (docs/spec/native-surfaces.md#top-layer), by the cases of docs/spec/cases/top-layer.json that the Rust
// host reads too.

import (
	"encoding/json"
	"math"
	"os"
	"path/filepath"
	"testing"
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
