package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// badgeBoxOf returns the box of the layout badge with the label and its text: the box holds the text as its child, and the box starts
// right of the navigation menu.
func badgeBoxOf(ns []ui.ElementNode, label string) (ui.ElementNode, ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Label == label && n.Bounds.X > 200 && n.Bounds.H == 20 {
			for _, child := range n.Children {
				if child.Text == label {
					return n, child, true
				}
			}
		}
		if box, text, ok := badgeBoxOf(n.Children, label); ok {
			return box, text, true
		}
	}
	return ui.ElementNode{}, ui.ElementNode{}, false
}

// The text of a badge stands in the middle of its box, as the .c-badge of the design (align-items center).
func TestTheBadgeTextStandsInTheMiddleOfItsBox(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	box, text, ok := badgeBoxOf(f.tester.ElementTree(), "목록")
	if !ok {
		t.Fatal("the set card holds no layout badge 목록 in a box of 20 points")
	}
	boxCentre := box.Bounds.Y + box.Bounds.H/2
	textCentre := text.Bounds.Y + text.Bounds.H/2
	if math.Abs(float64(textCentre-boxCentre)) > 0.5 {
		t.Fatalf("the badge text centre is %v, the box centre is %v", textCentre, boxCentre)
	}
}
