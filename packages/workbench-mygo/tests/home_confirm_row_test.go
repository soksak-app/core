package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// listNode returns the first node labelled label in tree order.
func listNode(nodes []ui.ElementNode, label string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Label == label {
			return node, true
		}
		if found, ok := listNode(node.Children, label); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// TestTheRemovalConfirmationAnswerIsInsetAsTheDesignLauncher checks that the remove answer of the removal confirmation sits 8 points from the
// right edge of the row, plus the 1 point border of the list (docs/design/settings-projects-plugins.html, .ln-row.conf keeps the right padding 8px of .ln-row).
func TestTheRemovalConfirmationAnswerIsInsetAsTheDesignLauncher(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	yes, ok := homeButtonNode(f.tester.ElementTree(), "빼기")
	if !ok {
		t.Fatal("the confirmation answer 빼기 is not drawn")
	}
	list, ok := listNode(f.tester.ElementTree(), "프로젝트")
	if !ok {
		t.Fatal("the project list is not drawn")
	}
	chrome := declaredChrome(t)
	want := chrome["space-2"] + chrome["pixel"]
	if inset := list.Bounds.X + list.Bounds.W - (yes.Bounds.X + yes.Bounds.W); math.Abs(float64(inset-want)) > 0.5 {
		t.Errorf("the answer 빼기 is %v points from the right edge of the list, want %v", inset, want)
	}
}
