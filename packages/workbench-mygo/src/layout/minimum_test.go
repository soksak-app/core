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
	if err := g.Resize(width, 600); err != nil {
		t.Fatal(err)
	}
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

// A plane of 1196 points holds the left sidebar at 100.9 points only, below the declared smallest sidebar width 120, so the sidebar is
// refused instead of standing as a sliver. A plane of 1296 points holds it at a width from 120 up to 201.67 points, so the largest whole
// px size below 190 is 189.
func TestAFittingSidebarBelowTheMinimumIsRefused(t *testing.T) {
	if size, err := fittingSize(minimumPlane(t, 1196), "x", 0, 120, 190); err != nil || size != 0 {
		t.Fatalf("the fitting size is %v (%v), below the minimum 120, and would stand as a sliver", size, err)
	}
	if size, err := fittingSize(minimumPlane(t, 1296), "x", 0, 120, 190); err != nil || size != 189 {
		t.Fatalf("the fitting size is %v (%v), not 189", size, err)
	}
}
