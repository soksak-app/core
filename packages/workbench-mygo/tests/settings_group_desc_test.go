package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The description of a section is at most the reading width w-reading (600) wide and wraps within it, the max-width of
// .set-group__desc in packages/workbench/settings.css (docs/spec/settings.md#controls). The test declares a help text size at which a
// description of the page look is wider than that width, so the bound shows on a description of the shipped pages.
func TestTheDescriptionOfASectionIsAtMostTheDescriptionWidth(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	const width = 600
	f := startedShellOf(t, acme(), declared.WithChrome("set-text-help", "40px"))
	f.tester.SetSize(1600, 1200)
	f.settle()
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	const description = "테마가 색과 형태의 기본값을 정하고, 모드는 그 테마의 밝은 쪽과 어두운 쪽을 고른다."
	node, ok := textNodeOf(f.tester.ElementTree(), description)
	if !ok {
		t.Fatalf("the page 모양 shows no description of the section 테마; the texts are %q", f.tester.Texts())
	}
	if node.Bounds.W > width+.01 {
		t.Fatalf("the section description is %v wide, want at most the reading width %v", node.Bounds.W, width)
	}
}
