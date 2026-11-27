package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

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

// TestASetCardHasTheLookOfTheDesign checks the set card as the .set-row of the design: on the background with the rule border, and with
// the rail border while the set is edited (docs/spec/settings.md#sidebar-sets).
func TestASetCardHasTheLookOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	palette := f.palette()
	opaque := func(c ui.Color) color.RGBA { return color.RGBA{c.R, c.G, c.B, 255} }
	bw := palette.BorderWidth
	var plain, edited int
	for _, node := range exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.set-card") {
		box := node.Bounds
		border, fill := f.pixelOf(box.X+box.W/2, box.Y+bw/2), f.pixelOf(box.X+box.W/2, box.Y+bw+1)
		if fill != opaque(palette.Bg) {
			t.Errorf("the set card %s is filled with %v, not the background %v", node.Label, fill, opaque(palette.Bg))
		}
		switch border {
		case opaque(palette.Rule):
			plain++
		case opaque(palette.Rail):
			edited++
		default:
			t.Errorf("the border of the set card %s is %v, neither the rule %v nor the rail %v", node.Label, border, opaque(palette.Rule), opaque(palette.Rail))
		}
	}
	if edited != 1 || plain == 0 {
		t.Fatalf("%d set cards have the rail border and %d the rule border, want the edited set alone with the rail", edited, plain)
	}
}
