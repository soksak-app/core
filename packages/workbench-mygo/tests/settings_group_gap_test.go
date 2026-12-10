package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// sectionGaps lists the gaps between the sections of a page: the children of the pane core.settings-tab.pane that are groups named
// after their title (settingsSection of the spec), in their order. A Slider of a row is a group named by its label too
// (controlsSlider), and the box of the rows of a section is a group named after the section (controlsBox), so a group of any other
// parent is no section: the rows of a box stand in the pitch of the rows, not set-grp-gap apart.
func sectionGaps(nodes []ui.ElementNode) []float32 {
	pane, ok := findExposed(nodes, "core.settings-tab.pane", "")
	if !ok {
		return nil
	}
	var gaps []float32
	var last *ui.ElementNode
	for i := range pane.Children {
		child := &pane.Children[i]
		if child.Role != ui.RoleGroup || child.Label == "" {
			continue
		}
		if last != nil && child.Bounds.Y >= last.Bounds.Y+last.Bounds.H {
			gaps = append(gaps, child.Bounds.Y-(last.Bounds.Y+last.Bounds.H))
		}
		last = child
	}
	return gaps
}

// The sections of a settings page stand set-grp-gap apart, the margin under each settingsSection of the spec
// (docs/spec/components/settings.json).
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
	gaps := sectionGaps(f.tester.ElementTree())
	if len(gaps) == 0 {
		t.Fatal("the page has no two sections one under the other")
	}
	for _, gap := range gaps {
		// A float32 position of a few hundred points holds one unit in the last place of about 6e-5, so a gap that sums positions is
		// compared within 1e-3 points.
		if math.Abs(float64(gap)-want) > 1e-3 {
			t.Fatalf("two sections stand %v apart, want set-grp-gap %v; the gaps are %v", gap, want, gaps)
		}
	}
}
