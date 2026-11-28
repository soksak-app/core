package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// nodeWithTextAt returns the first element with the text whose left edge is right of the navigation menu, the page head's text.
func nodeWithTextAt(ns []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, n := range ns {
		if n.Text == text && n.Bounds.X > 200 {
			return n, true
		}
		if got, ok := nodeWithTextAt(n.Children, text); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// headOfProjectScope opens the look page in the project scope, whose head holds the scope control, and returns the title, the description and
// the scope group of the head.
func headOfProjectScope(t *testing.T, width, height int) (ui.ElementNode, ui.ElementNode, ui.ElementNode) {
	t.Helper()
	root := "/Users/someone/work-tree/name"
	project := storedProject(tab("tab-aaaaaa", "other"))
	project["root"], project["identity"] = root, "identity of "+root
	f := newTabShell(t, &storedHost{projects: []map[string]any{project}})
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.tester.SetSize(width, height)
	f.settle()
	nodes := f.tester.ElementTree()
	title, ok := nodeWithTextAt(nodes, "모양")
	if !ok {
		t.Fatal("the head holds no title 모양")
	}
	description, ok := nodeWithTextAt(nodes, "테마와 모드, 카드의 간격·모서리·글꼴.")
	if !ok {
		t.Fatal("the head holds no description")
	}
	scope, ok := groupLabeled(nodes, "설정 범위")
	if !ok {
		t.Fatal("the head holds no scope group 설정 범위")
	}
	return title, description, scope
}

// When the scope control fits beside the title block, its top is the top of the title (docs/spec/settings.md#page-head).
func TestTheScopeControlOfAHeadStandsBesideTheTitleBlock(t *testing.T) {
	title, _, scope := headOfProjectScope(t, 1200, 900)
	if math.Abs(float64(scope.Bounds.Y-title.Bounds.Y)) > 0.5 {
		t.Fatalf("the scope group starts at y %v, the title at y %v: the scope control does not stand beside the title", scope.Bounds.Y, title.Bounds.Y)
	}
}

// When the scope control does not fit beside the title block, it wraps below the description with the head gap of 16 points between them
// (docs/spec/settings.md#page-head).
func TestTheScopeControlOfAHeadWrapsBelowTheDescriptionWithAGapOfSixteen(t *testing.T) {
	_, description, scope := headOfProjectScope(t, 480, 900)
	if gap := scope.Bounds.Y - (description.Bounds.Y + description.Bounds.H); math.Abs(float64(gap)-16) > 0.1 {
		t.Fatalf("the scope group wraps %v points below the description, want 16", gap)
	}
}
