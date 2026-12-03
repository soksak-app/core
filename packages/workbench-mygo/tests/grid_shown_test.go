package workbench_test

import (
	"encoding/json"
	"testing"
)

// While the settings tab is in front the window shows no card of the plane, so core.grid reports the plane as the empty rectangle
// and no card with a pane, as for a card that a fullscreen card hides (docs/spec/example-model.md#card-fullscreen), and the web hosts
// report the same values.
func TestTheGridReportsNoShownPlaneWhileTheSettingsTabIsInFront(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	f.click("core.chrome.settings", "")
	f.settle()
	value, err := f.shell.Registry().Read("core.grid")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var grid struct {
		Plane struct{ X, Y, W, H float64 }
		Cards []struct {
			ID   string
			Pane *int
		}
	}
	if err := json.Unmarshal(encoded, &grid); err != nil {
		t.Fatal(err)
	}
	if grid.Plane.X != 0 || grid.Plane.Y != 0 || grid.Plane.W != 0 || grid.Plane.H != 0 {
		t.Fatalf("core.grid reports the plane %+v while the settings tab is in front, want the empty rectangle", grid.Plane)
	}
	for _, card := range grid.Cards {
		if card.Pane != nil {
			t.Fatalf("card %s has the pane %d while the settings tab is in front, want null", card.ID, *card.Pane)
		}
	}
}
