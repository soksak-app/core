package layout

import "testing"

// minimumCut is the plane of 1296 points with a cut of three cards whose middle card has the share 0.12: its width is 0.12 of the
// cut less the two corridors of the gap 12, so the card is 152.64 points before a window sidebar takes room from the cut.
func minimumCut(t *testing.T) *Grid {
	t.Helper()
	return minimumPlane(t, 1296)
}

// minimumPlane is minimumCut of a plane of width points.
func minimumPlane(t *testing.T, width float64) *Grid {
	t.Helper()
	gap, minW, minH := 12.0, 127.0, 96.0
	g, err := New(nil, Options{Gap: &gap, MinWidth: &minW, MinHeight: &minH})
	if err != nil {
		t.Fatal(err)
	}
	leaf := func(id string) *Node { return &Node{Card: id} }
	state := State{Root: &Node{Cut: "x", Kids: []Kid{{0.44, leaf("main")}, {0.12, leaf("thin")}, {0.44, leaf("rest")}}}}
	if err := g.Replace(state); err != nil {
		t.Fatal(err)
	}
	g.Resize(width, 600)
	return g
}

// The insertion of a sidebar of 201.74 points leaves the card thin 126.9912 points, below its minimum 127 by 0.0088: the insertion is
// refused. The insertion of 201.6 points leaves 127.008 points and is accepted.
func TestInsertionRefusesACardBelowItsMinimumWithinTheTolerance(t *testing.T) {
	id := "left"
	below := 201.74
	if _, ok := minimumCut(t).InsertAt("x", 0, InsertInit{ID: &id, Size: &below}); ok {
		t.Fatal("the insertion leaves thin at 126.9912 points, below its minimum 127, and is accepted")
	}
	held := 201.6
	if _, ok := minimumCut(t).InsertAt("x", 0, InsertInit{ID: &id, Size: &held}); !ok {
		t.Fatal("the insertion leaves thin at 127.008 points, above its minimum, and is refused")
	}
}

