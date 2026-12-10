package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The line of a plugin counts each of its missing sections, and a plugin in a state without a remedy has no line, as the page
// reports it (docs/spec/plugins.md#missing-plugins).
func TestTheMissingLineCountsEverySectionOfAPlugin(t *testing.T) {
	frame := workbench.SidebarFrame{Missing: []workbench.MissingSection{{ID: "gone.a", Plugin: "gone"}, {ID: "gone.b", Plugin: "gone"}}}
	lines := workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: "available"} })
	if len(lines) != 1 || lines[0].Count != 2 || lines[0].Title != "고(gone)" || lines[0].Text != "플러그인이 없어 섹션 2개를 못 보여 준다." {
		t.Fatalf("the lines are %+v", lines)
	}
	lines = workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: "reload"} })
	if len(lines) != 0 {
		t.Fatalf("a reloading plugin has the lines %+v", lines)
	}
}

// A window sidebar draws no status line: its sidebar holds the head and the set, and the element core.sidebar.status is not declared
// for it (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestAWindowSidebarHasNoStatusLine(t *testing.T) {
	f := newSidebars(t, sidebarsEnvironment, sidebarsInstalled)
	var failed error
	tt := ui.NewTester(func(c *ui.Context) {
		f.sidebars.Begin()
		frame, err := f.sidebars.Frame("left", "spc-1", workbench.FocusedSurface{})
		if err != nil {
			failed = err
			return
		}
		frameSidebar(c, 190, 480, func(c *ui.Context, shown bool) {
			f.sidebars.Draw(c, frame, layout.Rect{X: 10, Y: 20, W: 190, H: 480}, shown)
		})
	}, 320, 520)
	if failed != nil {
		t.Fatal(failed)
	}
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.status", "left"); ok {
		t.Fatalf("the window sidebar draws a status line; the texts are %q", tt.Texts())
	}
}
