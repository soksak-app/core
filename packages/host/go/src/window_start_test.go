package host

import (
	"reflect"
	"testing"
)

// The first start of a window takes the snapshot that the window read before its creation, and it clears that snapshot, so a
// later start reads the snapshot again.
// contract: page.start.window-background-from-stored-theme
func TestTheFirstStartTakesTheSnapshotReadBeforeTheWindow(t *testing.T) {
	carried := Record{"common": Record{"theme": "nord", "mode": "dark"}}
	s := &Surfaces{firstStart: &windowStart{snapshot: carried}}
	snapshot, err := s.startSnapshot(&Host{})
	if err != nil {
		t.Fatalf("startSnapshot: %v", err)
	}
	if !reflect.DeepEqual(snapshot, carried) {
		t.Fatalf("first start read %v, want the snapshot read before the window %v", snapshot, carried)
	}
	if s.firstStart != nil {
		t.Fatal("the first start kept the snapshot read before the window")
	}
}
