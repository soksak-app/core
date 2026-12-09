package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The group caption of the project list is inset by the group padding of the design: 8 points above, 12 points at each side, inside the
// list border of 1 point (docs/design/settings-projects-plugins.html, .home-group__title: padding home-group-pad-top, home-group-pad-x).
func TestTheGroupCaptionIsInsetFromTheListBorder(t *testing.T) {
	f, first, _ := homeOfTwoProjects(t)
	f.run("core.home.pin", map[string]string{"project": first})
	f.settle()
	var list ui.ElementNode
	found := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			// The element tree reports a listbox as the platform list it is drawn as (ui/access.go: RoleListBox maps to
			// platform.RoleList with the selectable state), so the list is found by that role and its label.
			if node.Role == ui.RoleList && node.Label == "프로젝트" && !found {
				list, found = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	if !found {
		t.Fatalf("the home shows no project list")
	}
	caption, ok := f.tester.Find("고정")
	if !ok {
		t.Fatalf("the pinned group shows no caption; the texts are %q", f.tester.Texts())
	}
	if dx := caption.X - list.Bounds.X; math.Abs(float64(dx)-13) > 0.5 {
		t.Fatalf("the caption starts %v inside the list, want 13 (border 1 and padding 12)", dx)
	}
	if dy := caption.Y - list.Bounds.Y; math.Abs(float64(dy)-9) > 0.5 {
		t.Fatalf("the caption starts %v below the list top, want 9 (border 1 and padding 8)", dy)
	}
}
