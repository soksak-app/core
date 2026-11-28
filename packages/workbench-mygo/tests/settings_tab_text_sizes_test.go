package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// setCardNameAt returns the set card name: the text right of the navigation menu with weight 600.
func setCardNameAt(ns []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Text == text && n.Bounds.X > 200 && n.FontWeight == 600 {
			return n, true
		}
		if got, ok := setCardNameAt(n.Children, text); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// textNodeAt returns the text element with the text right of the navigation menu; a box that holds only that text has the same text
// content, so the search takes the text element itself.
func textNodeAt(ns []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Role == ui.RoleText && n.Text == text && n.Bounds.X > 200 {
			return n, true
		}
		if got, ok := textNodeAt(n.Children, text); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// TestTheSettingsTabTextsHaveTheDesignSizes checks the text sizes of the settings tab: the set card name is 12.5 points, the select value
// 12.5 points and the row caption 11.5 points.
func TestTheSettingsTabTextsHaveTheDesignSizes(t *testing.T) {
	cases := []struct {
		name   string
		page   string
		text   string
		size   float32
		locate func(ns []ui.ElementNode, text string) (ui.ElementNode, bool)
	}{
		{"set card name", "sets", "하나", 12.5, setCardNameAt},
		{"select value", "look", "시스템 고정폭", 12.5, textNodeAt},
		{"row caption", "look", "카드 모서리의 둥글기.", 11.5, nodeWithTextAt},
	}
	for _, tc := range cases {
		f := settingsMetricsPage(t, tc.page)
		node, ok := tc.locate(f.tester.ElementTree(), tc.text)
		if !ok {
			t.Errorf("%s: the page %s holds no text %q", tc.name, tc.page, tc.text)
			continue
		}
		if node.FontSize != tc.size {
			t.Errorf("%s: the text %q is %v points, the design gives %v", tc.name, tc.text, node.FontSize, tc.size)
		}
	}
}
