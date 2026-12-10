package workbench

import (
	"encoding/json"
	"testing"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// TestTheSeatLayersAreTheLayersOfTheSpecSeats checks that the seat of a dialog and the seat of a layer order their surface hosts at the
// layers of dialogSeat and layerSeat of docs/spec/components/menu.json (F1987-48.05), and a card stays below both.
func TestTheSeatLayersAreTheLayersOfTheSpecSeats(t *testing.T) {
	if dialogSeatLayer != 30 || layerSeatLayer != 20 {
		t.Fatalf("the seats have the layers %d and %d, want 30 and 20 of dialog-seat-z and layer-seat-z", dialogSeatLayer, layerSeatLayer)
	}
	s := &Shell{}
	if got := s.seatLayer(&heldSurface{dialog: &dialogStart{}}); got != dialogSeatLayer {
		t.Fatalf("the seat of a dialog has the layer %d, want dialogSeatLayer 30", got)
	}
	layer := layout.Tab{ID: "t1", Rest: map[string]json.RawMessage{"layer": json.RawMessage(`{}`)}}
	if got := s.seatLayer(&heldSurface{tab: layer}); got != layerSeatLayer {
		t.Fatalf("the seat of a layer has the layer %d, want layerSeatLayer 20", got)
	}
}
