package workbench_test

import (
	"math"
	"testing"
)

// TestTheHomeRowButtonsAreTheDesignSmallIconButton checks that the pin and remove buttons of a selected row are 24 points square, the
// design's .c-btn.sm.icon (settings-36 11.html, .c-btn.sm.icon at 24px), as the web row buttons are.
func TestTheHomeRowButtonsAreTheDesignSmallIconButton(t *testing.T) {
	f, alpha, _ := homeOfTwoProjects(t)
	selectRow(t, f, alpha)
	for _, name := range []string{"core.home.pin", "core.home.remove-ask"} {
		node, ok := exposedNode(f.tester.ElementTree(), name, alpha)
		if !ok {
			t.Fatalf("no element %s %q", name, alpha)
		}
		if math.Abs(float64(node.Bounds.W-24)) > 0.5 || math.Abs(float64(node.Bounds.H-24)) > 0.5 {
			t.Errorf("the row button %s is %v by %v, want 24 by 24", name, node.Bounds.W, node.Bounds.H)
		}
	}
}
