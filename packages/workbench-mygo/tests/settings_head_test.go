package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The head of a settings page has the height of its content, so the scrolling pane starts below the last line of the head and covers
// none of it: the scope row of the page 모양 stands above the pane (docs/spec/settings.md#pages).
func TestThePaneStartsBelowTheContentOfTheHead(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.runQuiet("core.settings.open", nil)
	f.settle()
	pane := f.box("core.settings-tab.pane", "")
	var scopes *ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for i := range nodes {
			if nodes[i].Label == "설정 범위" {
				scopes = &nodes[i]
			}
			walk(nodes[i].Children)
		}
	}
	walk(f.tester.ElementTree())
	if scopes == nil {
		t.Fatalf("the page 모양 has no scope row: %q", f.tester.Texts())
	}
	if bottom := scopes.Bounds.Y + scopes.Bounds.H; bottom > pane.Y+0.5 {
		t.Fatalf("the scope row ends at y %v, below the start of the pane at y %v, which covers it", bottom, pane.Y)
	}
}
