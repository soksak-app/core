package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
)

// pathInk is the width of the drawn text in the box: from the first to the last column that holds a pixel other than the page color at
// the end of the box.
func pathInk(f *shellFixture, box ui.Rect) float32 {
	f.t.Helper()
	background := f.pixelOf(box.X+box.W-1, box.Y+1)
	first, last := float32(-1), float32(-1)
	for x := box.X; x < box.X+box.W-1; x += 0.5 {
		for y := box.Y; y < box.Y+box.H; y += 0.5 {
			if f.pixelOf(x, y) != background {
				if first < 0 {
					first = x
				}
				last = x
				break
			}
		}
	}
	if first < 0 {
		f.t.Fatalf("the box %+v draws no text", box)
	}
	return last - first
}

// A path of the settings tab is the path of the design (.ln-path, .integ-p): its text in the UI mono font at set-text-xs. The folder
// caption of the project scope and the path of the folder control are drawn so, and their ink is as wide as the path in that font
// (docs/spec/settings.md#page-head, docs/spec/settings.md#controls).
func TestTheFolderPathsAreInTheMonoFontAtTheSmallestSize(t *testing.T) {
	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.settle()
	caption, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.folder", "")
	if !ok {
		t.Fatalf("the project scope has no folder caption in %q", f.tester.Texts())
	}
	check := func(what, text string, box ui.Rect) {
		t.Helper()
		want := monoWidth(t, text, "set-text-xs")
		// The ink starts and ends inside the advance of the first and the last glyph: a mono glyph stands in the middle of its advance, so
		// the ink is up to three pixels narrower. The text font draws these paths more than ten pixels narrower.
		if got := pathInk(f, box); math.Abs(float64(want-got)) > 3 {
			t.Errorf("%s %q has ink %v wide, want the width %v of the mono font at set-text-xs", what, text, got, want)
		}
	}
	check("the folder caption", caption.Label, caption.Bounds)
	f.run("core.settings-tab.scope", map[string]any{"scope": "common"})
	f.settle()
	tree := f.tester.ElementTree()
	row, ok := nodeLabeled(tree, "~/Projects")
	if !ok {
		t.Fatalf("no folder control of projectsFolder in %q", f.tester.Texts())
	}
	browse, ok := exposedNode(tree, "core.settings-tab.choose-folder", "projectsFolder")
	if !ok {
		t.Fatalf("no button 찾아보기 of projectsFolder in %q", f.tester.Texts())
	}
	check("the path of the folder control", row.Label, ui.Rect{X: row.Bounds.X, Y: row.Bounds.Y, W: browse.Bounds.X - row.Bounds.X, H: row.Bounds.H})
}
