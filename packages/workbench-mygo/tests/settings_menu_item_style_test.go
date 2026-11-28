package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// menuItemOf returns the button of the settings menu item with the text and the element of its label, which is the child with the text.
// The button is left of the page content, and it carries the text of its label.
func menuItemOf(ns []ui.ElementNode, text string) (ui.ElementNode, ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Text == text && n.Bounds.X < 200 && len(n.Children) > 0 {
			for _, child := range n.Children {
				if child.Text == text {
					return n, child, true
				}
			}
		}
		if button, label, ok := menuItemOf(n.Children, text); ok {
			return button, label, true
		}
	}
	return ui.ElementNode{}, ui.ElementNode{}, false
}

// The text of a settings menu item is 12.5 points, and the item has the radius set-r of 6 points, the design's .set-button--nav.
func TestTheSettingsMenuItemHasTheDesignTextSizeAndRadius(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	button, label, ok := menuItemOf(f.tester.ElementTree(), "모양")
	if !ok {
		t.Fatal("the menu holds no item 모양")
	}
	if label.FontSize != 12.5 {
		t.Fatalf("the menu item text is %v points, the design gives 12.5", label.FontSize)
	}
	if button.Radius != [4]float32{6, 6, 6, 6} {
		t.Fatalf("the menu item radius is %v, the design gives 6 on every corner", button.Radius)
	}
}
