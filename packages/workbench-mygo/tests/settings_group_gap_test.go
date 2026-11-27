package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// stackedGroups lists the gaps between the groups of a tree that stand one under the other in one parent, as the sections of a
// settings page do.
func stackedGroups(nodes []ui.ElementNode) []float32 {
	var gaps []float32
	for _, node := range nodes {
		var last *ui.ElementNode
		for i := range node.Children {
			child := &node.Children[i]
			if child.Role != ui.RoleGroup || child.Label == "" {
				continue
			}
			if last != nil && child.Bounds.Y >= last.Bounds.Y+last.Bounds.H {
				gaps = append(gaps, child.Bounds.Y-(last.Bounds.Y+last.Bounds.H))
			}
			last = child
		}
		gaps = append(gaps, stackedGroups(node.Children)...)
	}
	return gaps
}

// The sections of a settings page stand set-grp-gap apart, the margin under each .set-group of packages/workbench/settings.css
// (docs/spec/settings.md#controls).
func TestTheSectionsOfAPageStandTheGroupGapApart(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want, ok := declared.Metric("set-grp-gap")
	if !ok {
		t.Fatal("workbench.json declares no metric set-grp-gap")
	}
	gaps := stackedGroups(f.tester.ElementTree())
	if len(gaps) == 0 {
		t.Fatal("the page has no two sections one under the other")
	}
	for _, gap := range gaps {
		if gap != float32(want) {
			t.Fatalf("two sections stand %v apart, want set-grp-gap %v; the gaps are %v", gap, want, gaps)
		}
	}
}
