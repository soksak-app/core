package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The page head of the settings tab stands inside the content pane with the padding of the design: 24 points at each side and
// 16 points at the top (set-pad-x, space-4 and docs/spec/settings.md#pages).
func TestTheSettingsPageHeadStandsInsideThePaneWithTheDesignPadding(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	nodes := f.tester.ElementTree()
	content, ok := exposedNode(nodes, "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no content pane of the settings tab")
	}
	// The look page draws the preview of the cards first, as its declaration orders the sections, so the page starts with the preview box
	// (docs/spec/settings.md#pages).
	head, ok := labeledNode(content.Children, "미리보기")
	if !ok {
		t.Fatalf("no preview 미리보기 in %q", f.tester.Texts())
	}
	padX, _ := declared.Metric("set-pad-x")
	padTop, _ := declared.Metric("space-4")
	if got := head.Bounds.X - content.Bounds.X; got != float32(padX) {
		t.Fatalf("the page head starts %v inside the pane, not the design padding %v", got, padX)
	}
	if got := head.Bounds.Y - content.Bounds.Y; got != float32(padTop) {
		t.Fatalf("the page head starts %v below the pane top, not the design padding %v", got, padTop)
	}
}

// labeledNode returns the first element of the tree with the label, leaf or container.
func labeledNode(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Label == label {
			return node, true
		}
		if found, ok := labeledNode(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}
