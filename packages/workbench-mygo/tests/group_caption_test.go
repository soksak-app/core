package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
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
			if node.Role == ui.RoleListBox && node.Label == "프로젝트" && !found {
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
	// The caption is one text whose padding stands inside its box (.home-group__title), so its box starts at the list border and is as
	// high as the padding and the line of set-text-xs.
	if dx, dy := caption.X-list.Bounds.X, caption.Y-list.Bounds.Y; math.Abs(float64(dx)-1) > 0.5 || math.Abs(float64(dy)-1) > 0.5 {
		t.Fatalf("the caption box starts %v, %v inside the list, want the border 1", dx, dy)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float64 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no %s", name)
		}
		return value
	}
	line := math.Floor(metric("set-text-xs")*metric("line-height") + 1e-3)
	if want := metric("home-group-pad-top") + line + metric("home-group-pad-bottom"); math.Abs(float64(caption.H)-want) > 0.5 {
		t.Fatalf("the caption is %v high, want the padding 8 and 4 around the line %v", caption.H, line)
	}
}
