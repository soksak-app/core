package workbench_test

import (
	"math"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// TestTheHomeRowButtonsAreTheDesignSmallIconButton checks that the pin and remove buttons of a selected row are 24 points square, the
// design's .c-btn.sm.icon (docs/design/settings-projects-plugins.html, .c-btn.sm.icon at 24px), as the web row buttons are.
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

// TestTheHomeRowNameButtonIsAsWideAsItsName checks that the name button of a row, the element core.home.open, is as wide as the name, as
// the web .home-row__name is an inline-flex box (docs/spec/projects.md), not the width of the column.
func TestTheHomeRowNameButtonIsAsWideAsItsName(t *testing.T) {
	f, alpha, _ := homeOfTwoProjects(t)
	tree := f.tester.ElementTree()
	open, ok := exposedNode(tree, "core.home.open", alpha)
	if !ok {
		t.Fatalf("no element core.home.open %q", alpha)
	}
	column, ok := parentOf(tree, open.ID)
	if !ok {
		t.Fatal("the name button has no column")
	}
	if open.Bounds.W >= column.Bounds.W/2 {
		t.Fatalf("the name button is %v wide in a column of %v, want the width of its name", open.Bounds.W, column.Bounds.W)
	}
}

// TestTheHomeRowButtonsStandApartByTheActionGap checks that the × button stands home-ra-gap after the pin button, as the web
// .home-row__actions holds both with the gap home-ra-gap.
func TestTheHomeRowButtonsStandApartByTheActionGap(t *testing.T) {
	f, alpha, _ := homeOfTwoProjects(t)
	selectRow(t, f, alpha)
	tree := f.tester.ElementTree()
	pin, okPin := exposedNode(tree, "core.home.pin", alpha)
	remove, okRemove := exposedNode(tree, "core.home.remove-ask", alpha)
	if !okPin || !okRemove {
		t.Fatalf("the selected row has no pin or × button")
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want, ok := declared.Metric("home-ra-gap")
	if !ok {
		t.Fatal("the chrome metric home-ra-gap is not declared")
	}
	if gap := remove.Bounds.X - (pin.Bounds.X + pin.Bounds.W); math.Abs(float64(gap)-want) > 0.5 {
		t.Fatalf("the × button stands %v after the pin button, want home-ra-gap %v", gap, want)
	}
}

// TestAHomeRowKeepsThePlaceOfItsButtonsWhileTheyAreHidden checks that the meta of a row that shows no buttons ends where the meta of a
// selected row ends, as the web row keeps the place of its hidden buttons, so a hover moves nothing.
func TestAHomeRowKeepsThePlaceOfItsButtonsWhileTheyAreHidden(t *testing.T) {
	f, alpha, _ := homeOfTwoProjects(t)
	selectRow(t, f, alpha)
	var ends []float32
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if strings.HasPrefix(node.Text, "스페이스 ") && len(node.Children) == 0 {
				ends = append(ends, node.Bounds.X+node.Bounds.W)
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	if len(ends) != 2 {
		t.Fatalf("the home shows %d space counts, want one in each of the two rows", len(ends))
	}
	if math.Abs(float64(ends[0]-ends[1])) > 0.5 {
		t.Fatalf("the meta of the rows ends at %v, want the same end in the selected row and the other row", ends)
	}
}

// TestTheNoResultsNoteHasTheEmptyPadding checks that the note of an unmatched search, the element core.home.no-results, pads its line by
// home-empty-pad-y above and below, as the web .home-no-results does.
func TestTheNoResultsNoteHasTheEmptyPadding(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.home.search", map[string]string{"query": "nothing"})
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	pad, ok := declared.Metric("home-empty-pad-y")
	if !ok {
		t.Fatal("the chrome metric home-empty-pad-y is not declared")
	}
	if note := f.box("core.home.no-results", ""); float64(note.H) < 2*pad+10 {
		t.Fatalf("the note is %v high, want its line and home-empty-pad-y %v above and below", note.H, pad)
	}
}
