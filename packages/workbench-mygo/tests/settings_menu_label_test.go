package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// menuLabelNodes gives the paragraph nodes of the tree whose text is text.
func menuLabelNodes(nodes []ui.ElementNode, text string) []ui.ElementNode {
	var found []ui.ElementNode
	for _, n := range nodes {
		if n.Text == text && n.Role == ui.RoleParagraph {
			found = append(found, n)
		}
		found = append(found, menuLabelNodes(n.Children, text)...)
	}
	return found
}

// The group labels of the settings menu are settingsMenuLabel of the spec: paragraphs of small muted text at the strong weight 600,
// the .c-nav-h of the design (docs/spec/settings.md#menu, F1987-7.24).
func TestTheGroupLabelsOfTheSettingsMenuAreParagraphsAtTheStrongWeight(t *testing.T) {
	nodes := settingsMetricsPage(t, "look").tester.ElementTree()
	for _, label := range []string{"설정", "플러그인"} {
		found := menuLabelNodes(nodes, label)
		if len(found) != 1 {
			t.Errorf("the menu holds %d paragraphs %q, want the one group label", len(found), label)
			continue
		}
		if found[0].FontWeight != 600 {
			t.Errorf("the group label %q is drawn at weight %d, the spec gives weight-strong 600", label, found[0].FontWeight)
		}
	}
}
