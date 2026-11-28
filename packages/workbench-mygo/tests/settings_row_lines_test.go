package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// overlaps says whether two boxes share an area.
func overlaps(a, b ui.Rect) bool {
	return a.X < b.X+b.W && b.X < a.X+a.W && a.Y < b.Y+b.H && b.Y < a.Y+a.H
}

// textLeaf is the drawn text node of text, which fails the test when the page draws none.
func textLeaf(f *shellFixture, text string) ui.ElementNode {
	f.t.Helper()
	node, ok := nodeLabeled(f.tester.ElementTree(), text)
	if !ok {
		f.t.Fatalf("no text %q: %q", text, f.tester.Texts())
	}
	return node
}

// The row of the project folder is the row of the web page: its label in the label area, and the path and the button core.settings-tab.choose-folder
// in the control column, each in its own place (docs/spec/settings.md#controls).
func TestTheFolderRowDrawsItsPathBesideItsButton(t *testing.T) {
	f := settingsMetricsPage(t, "workspace")
	path, button := textLeaf(f, "~/Projects").Bounds, exposedNodeOf(f, "core.settings-tab.choose-folder", "projectsFolder").Bounds
	if path.H <= 0 || overlaps(path, button) {
		t.Errorf("the path %+v and the button %+v of the folder row overlap", path, button)
	}
	// The select of the project tab position fills the control column of its row.
	font := exposedNodeOf(f, "core.settings-tab.choice", "projectTabs").Bounds
	if path.X < font.X || button.X+button.W > font.X+font.W+0.5 {
		t.Errorf("the path %+v and the button %+v stand outside the control column %v..%v", path, button, font.X, font.X+font.W)
	}
	// The label is the label of projectsFolder on the line of the path; the group name above the box has the same text.
	var label ui.ElementNode
	found := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Label == "프로젝트 폴더" && len(node.Children) == 0 && node.Bounds.Y+node.Bounds.H > path.Y && node.Bounds.Y < path.Y+path.H {
				label, found = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	if !found {
		t.Fatalf("the folder row draws no label 프로젝트 폴더 beside its path %+v", path)
	}
	if label.Bounds.X+label.Bounds.W > font.X {
		t.Errorf("the label %+v of the folder row stands in the control column from %v", label.Bounds, font.X)
	}
}

// The name of a set and the line of its layout badge stand one under the other in the set card, without overlap.
func TestTheNameOfASetStandsAboveItsBadge(t *testing.T) {
	f := settingsMetricsPage(t, "sets")
	name, badge := textLeaf(f, "하나").Bounds, textLeaf(f, "목록").Bounds
	if name.H <= 0 || overlaps(name, badge) {
		t.Errorf("the name %+v and the badge %+v of the set overlap", name, badge)
	}
}

// A row of the page installed holds only its plugin row: the next plugin row starts one row height, the row padding above and below and
// the edge line between them after it, with no empty room above its name.
func TestAPluginRowHasNoRoomAboveItsName(t *testing.T) {
	f := settingsMetricsPage(t, "plugins")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padY, _ := declared.Metric("set-row-pad-y")
	edge := float64(f.palette().BorderWidth)
	acme, plain := exposedNodeOf(f, "core.settings-tab.plugin-row", "acme").Bounds, exposedNodeOf(f, "core.settings-tab.plugin-row", "plain").Bounds
	if got, want := plain.Y-acme.Y, acme.H+float32(2*padY+edge); math.Abs(float64(got-want)) > 0.5 {
		t.Errorf("the plugin row plain starts %v after acme; want its height %v, the row padding and the edge line, %v", got, acme.H, want)
	}
}
