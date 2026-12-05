package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// toastBodyNode finds the element whose label is the body text of a toast.
func toastBodyNode(f *tabShell, body string) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Label == body {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// TestTheToastBodyIsDrawnInFg: the body text of a toast is drawn in the token fg, as the design's .c-toast draws its text in fg
// (docs/design/settings-projects-plugins.html, line 324). The toast is raised with a message whose text after its title is the body.
func TestTheToastBodyIsDrawnInFg(t *testing.T) {
	f := noticeShell(t, nil, "first failed: body text")
	f.run(t, "core.settings.theme", `{"name":"midnight","mode":"dark"}`)
	f.settle()
	const body = "body text"
	node, ok := toastBodyNode(f, body)
	if !ok {
		t.Fatalf("the toast body is not drawn; texts %q", f.tester.Texts())
	}
	fg, fg3 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg3")
	if closeMarkPixels(f, node, fg) == 0 {
		t.Fatalf("the toast body draws no fg %v pixel", fg)
	}
	if n := closeMarkPixels(f, node, fg3); n > 0 {
		t.Fatalf("the toast body draws %d fg3 %v pixels, want fg only", n, fg3)
	}
}
