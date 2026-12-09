package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A chip of a section whose plugin is not loaded is the .set-chip--missing of packages/workbench/settings.css: the whole chip stands at
// set-miss-opacity, so its bg4 fill, read just inside its start where its name does not reach, is the fill of a loaded chip at that
// share over the page just above it (docs/spec/plugins.md#missing-plugins).
func TestAMissingSectionChipDrawsAtTheMissOpacity(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := float32(declared.ChromeNumber("set-miss-opacity", ""))
	host := acme()
	host.common = map[string]any{"sets": []any{map[string]any{"id": "set-1", "title": "하나", "sections": []any{"acme.files", "gone.view"}, "layout": "list"}}, "links": []any{}}
	f := newShell(t, host)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.settle()
	inside := func(box ui.Rect) (float32, float32) { return box.X + 3, box.Y + box.H/2 }
	loaded := f.box("core.settings-tab.value-chip", "chip:set-1:0")
	missing := f.box("core.settings-tab.value-chip", "chip:set-1:1")
	fill := f.pixelOf(inside(loaded))
	base := f.pixelOf(missing.X+missing.W/2, missing.Y-2)
	want := dimmed(base, fill, share)
	if got := f.pixelOf(inside(missing)); !near(got, want) {
		t.Fatalf("the chip of the missing section gone.view draws %v, want %v: the fill %v of a loaded chip at opacity %v over %v", got, want, fill, share, base)
	}
}
