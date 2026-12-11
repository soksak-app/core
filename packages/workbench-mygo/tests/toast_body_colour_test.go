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

// TestTheToastBodyIsDrawnInFg: the body text of a toast is the part toastText of docs/spec/components/toast.json in the token fg2, as the
// notice center draws its text (F1987-6.33, docs/spec/host-parity.md#components-from-one-spec), and the title above it keeps fg. The
// toast is raised with a message whose text after its title is the body.
func TestTheToastBodyIsDrawnInFg(t *testing.T) {
	f := noticeShell(t, nil, "first failed: body text")
	f.run(t, "core.settings.theme", `{"name":"midnight","mode":"dark"}`)
	f.settle()
	const body = "body text"
	node, ok := toastBodyNode(f, body)
	if !ok {
		t.Fatalf("the toast body is not drawn; texts %q", f.tester.Texts())
	}
	fg, fg2 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg2")
	if closeMarkPixels(f, node, fg2) == 0 {
		t.Fatalf("the toast body draws no fg2 %v pixel", fg2)
	}
	if n := closeMarkPixels(f, node, fg); n > 0 {
		t.Fatalf("the toast body draws %d fg %v pixels, want fg2 only", n, fg)
	}
}
