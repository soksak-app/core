package layout_test

import (
	"testing"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// TestHeadButtonAnswersProbeOncePerLayout checks that the answers that enable the head buttons of a card (CanSplit toward right and
// bottom, CanGroup, CanClose) try the change once per state of the layout (docs/spec/groups.md#headers): every draw asks them for
// every header, so a draw that follows no change of the layout tries nothing, and a change of the layout gives answers of the new
// layout.
func TestHeadButtonAnswersProbeOncePerLayout(t *testing.T) {
	gap, minimum, width, height := 8.0, 120.0, 1000.0, 600.0
	grid, err := layout.New(nil, layout.Options{Gap: &gap, MinSize: &minimum, Width: &width, Height: &height})
	if err != nil {
		t.Fatal(err)
	}
	tree := layout.NewGroupTree(grid, layout.GroupOptions{Head: 30}, grid.Cards()[0].ID, 0)
	first := grid.Cards()[0].ID
	if _, _, err := tree.CreateGroup(first, "right", nil, false); err != nil {
		t.Fatal(err)
	}
	answers := func() []bool {
		var out []bool
		for _, card := range grid.Cards() {
			out = append(out, tree.CanSplit(card.ID, "right"), tree.CanSplit(card.ID, "bottom"), tree.CanGroup(card.ID), tree.CanClose(card.ID))
		}
		return out
	}
	answers()
	before := tree.Probes()
	answers()
	if tried := tree.Probes() - before; tried != 0 {
		t.Fatalf("a second draw without a change of the layout tried %d changes", tried)
	}
	// Each answer follows the layout: split toward right until the layout refuses it, and every answer before a split is its result.
	last := grid.Cards()[len(grid.Cards())-1].ID
	for i := 0; i < 8; i++ {
		answers()
		can := tree.CanSplit(last, "right")
		born, err := tree.Split(last, "right", nil, false)
		if can != (err == nil) {
			t.Fatalf("split %d of %s: CanSplit answered %v and Split returned %v", i+1, last, can, err)
		}
		if err != nil {
			return
		}
		last = born
	}
	t.Fatalf("the layout took eight splits toward right of cards at least %v wide in %v", minimum, width)
}
