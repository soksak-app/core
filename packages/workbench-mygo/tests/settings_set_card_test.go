package workbench_test

import "testing"

// TestASetRowIsDrawnAsACardWithItsActionsInASecondColumn checks the set row of Sidebar sets as the card of the design's .set-row: the
// name starts inside the card at the padding of 12 points after the border of 1 point, and the button 삭제 ends inside the card at the same
// padding, so the actions stand in a second column of the row (docs/spec/settings.md#sidebar-sets).
func TestASetRowIsDrawnAsACardWithItsActionsInASecondColumn(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	card := exposedNodeOf(f, "core.settings-tab.set-card", "set-2")
	title := exposedNodeOf(f, "core.settings-tab.set-title", "set-title:set-2")
	remove := exposedNodeOf(f, "core.settings-tab.delete", "delete:set-2")
	const inset = 13 // the border of 1 point and the padding of 12 points
	if title.Bounds.X != card.Bounds.X+inset {
		t.Fatalf("the name starts at x %v, want the card start %v plus %v", title.Bounds.X, card.Bounds.X, inset)
	}
	if end := remove.Bounds.X + remove.Bounds.W; end != card.Bounds.X+card.Bounds.W-inset {
		t.Fatalf("the button 삭제 ends at x %v, want the card end %v less %v", end, card.Bounds.X+card.Bounds.W, inset)
	}
	if remove.Bounds.X <= title.Bounds.X {
		t.Fatalf("the button 삭제 does not stand in a second column: x %v after the name at x %v", remove.Bounds.X, title.Bounds.X)
	}
}
