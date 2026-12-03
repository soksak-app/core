package workbench_test

import (
	"testing"
)

// TestTheCardsStandTheGutterInsideTheWindowEdges reads the first content card of the grid in window coordinates at 1200 by 800 points.
// The design (docs/design/settings-projects-plugins.html, .cards padding and gap = --gut) puts every card --gut (12 points) inside the plane on all four sides:
// the title bar is 38 points, the space row is 31 points (22 + 2 x 4 + 1), and the status bar is 24 points at the bottom. So the card
// top is 38 + 31 + 12 = 81, and the card bottom is the status bar top minus 12, which is 800 - 24 - 12 = 764.
func TestTheCardsStandTheGutterInsideTheWindowEdges(t *testing.T) {
	f, _ := surfaceShell(t)
	f.settle()
	grid := status[struct {
		Plane map[string]float64 `json:"plane"`
		Cards []struct {
			ID    string  `json:"id"`
			Y     float64 `json:"y"`
			H     float64 `json:"h"`
			Group bool    `json:"group"`
		} `json:"cards"`
	}](t, f, "core.grid")
	var first *struct {
		ID    string  `json:"id"`
		Y     float64 `json:"y"`
		H     float64 `json:"h"`
		Group bool    `json:"group"`
	}
	for i := range grid.Cards {
		if !grid.Cards[i].Group {
			first = &grid.Cards[i]
			break
		}
	}
	if first == nil {
		t.Fatalf("the grid holds no content card: %+v", grid.Cards)
	}
	const wantTop, wantBottom = 81.0, 764.0
	top := grid.Plane["y"] + first.Y
	bottom := top + first.H
	if top != wantTop || bottom != wantBottom {
		t.Fatalf("the first card spans %v to %v, want %v to %v (plane y %v h %v, card y %v h %v)",
			top, bottom, wantTop, wantBottom, grid.Plane["y"], grid.Plane["h"], first.Y, first.H)
	}
}
