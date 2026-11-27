package workbench_test

import (
	"image/color"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The window sidebar of a set with a section of a plugin that is not loaded shows the warning of that plugin as its notice, with the title
// and the text (docs/spec/plugins.md#missing-plugins).
func TestTheMissingSectionOfAWindowSidebarShowsItsLine(t *testing.T) {
	f := newTabShell(t, &storedHost{installed: sidebarsInstalled, environment: []byte(sidebarsEnvironment),
		projects: []map[string]any{gridProject(oneCard(tab("tab-aaaaaa", "plain")))}})
	f.open(t)
	if !f.tester.HasText("gone 플러그인이 없어 섹션 1개를 못 보여 준다") {
		t.Fatalf("the sidebar shows %q", f.tester.Texts())
	}
}

// The warning of a window sidebar is one line at the top of the sidebar, with the element core.sidebar.missing of its plugin, and no
// status line notice (docs/spec/external-sidebars.md#sidebar-head-and-edge, docs/spec/plugins.md#missing-plugins).
func TestTheMissingLineOfAWindowSidebarStandsAtItsTop(t *testing.T) {
	f := newSidebars(t, sidebarsEnvironment, sidebarsInstalled)
	var failed error
	tt := ui.NewTester(func(c *ui.Context) {
		f.sidebars.Begin()
		frame, err := f.sidebars.Frame("left", "spc-1", workbench.FocusedSurface{})
		if err != nil {
			failed = err
			return
		}
		f.sidebars.Draw(c, frame, layout.Rect{X: 10, Y: 20, W: 190, H: 480})
	}, 320, 520)
	if failed != nil {
		t.Fatal(failed)
	}
	element(t, tt, "core.sidebar.missing", "left:gone")
	if !tt.HasText("gone 플러그인이 없어 섹션 1개를 못 보여 준다") {
		t.Fatalf("the sidebar shows %q", tt.Texts())
	}
}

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

// missingMetric returns the declared chrome metric name in points.
func missingMetric(t *testing.T, name string) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	value, ok := declared.Metric(name)
	if !ok {
		t.Fatalf("no chrome metric %s", name)
	}
	return float32(value)
}

// hasPixel reports whether a pixel of the box has the color want.
func hasPixel(f *shellFixture, box ui.Rect, want ui.Color) bool {
	target := color.RGBA{want.R, want.G, want.B, 255}
	for y := box.Y; y < box.Y+box.H; y++ {
		for x := box.X; x < box.X+box.W; x++ {
			if f.pixelOf(x, y) == target {
				return true
			}
		}
	}
	return false
}

// The warning line of a sidebar is the side form of the missing note of the design: the warn icon in its column sidebar-miss-col wide
// before the text, in the warning color, and the set of the sidebar starts space-2 under the note (docs/spec/plugins.md#missing-plugins).
func TestTheMissingLineOfASidebarIsTheMissingNoteOfTheDesign(t *testing.T) {
	f := newTabShell(t, &storedHost{installed: sidebarsInstalled, environment: []byte(sidebarsEnvironment),
		projects: []map[string]any{gridProject(oneCard(tab("tab-aaaaaa", "plain")))}})
	f.open(t)
	tree := f.elementTree()
	note, ok := keyed(tree, "core.sidebar.missing", "left:gone")
	if !ok {
		t.Fatalf("no missing note in %q", f.tester.Texts())
	}
	margin, column := missingMetric(t, "space-2"), missingMetric(t, "sidebar-miss-col")
	text := textLeaf(f.shellFixture, "gone 플러그인이 없어 섹션 1개를 못 보여 준다").Bounds
	gap := missingMetric(t, "miss-gap")
	if want := note.Bounds.X + column + gap; math.Abs(float64(text.X-want)) > 0.5 {
		t.Errorf("the text of the note starts at x %v, not after the icon column and the gap at %v", text.X, want)
	}
	if want := note.Bounds.Y; math.Abs(float64(text.Y-want)) > 0.5 {
		t.Errorf("the text of the note starts at y %v, not at the top of the note at %v", text.Y, want)
	}
	if f.tester.HasText("⚠") {
		t.Error("the note draws the mark ⚠ in place of the warn icon")
	}
	if !hasPixel(f.shellFixture, note.Bounds, f.palette().Warn) {
		t.Errorf("no pixel of the note %+v has the warning color %v", note.Bounds, f.palette().Warn)
	}
	set, ok := keyed(tree, "core.sidebar", "left")
	if !ok {
		t.Fatal("the sidebar has no set")
	}
	if want := note.Bounds.Y + note.Bounds.H + margin; math.Abs(float64(set.Bounds.Y-want)) > 0.5 {
		t.Errorf("the set starts at y %v, not space-2 under the note at %v", set.Bounds.Y, want)
	}
}

// A set card draws the same missing note in its body, the warn icon before the text, in the warning color
// (docs/spec/plugins.md#missing-plugins).
func TestTheMissingLineOfASetCardIsTheMissingNoteOfTheDesign(t *testing.T) {
	f := newTabShell(t, &storedHost{installed: sidebarsInstalled, environment: []byte(sidebarsEnvironment),
		projects: []map[string]any{gridProject(oneCard(tab("tab-aaaaaa", "plain")))}})
	f.open(t)
	f.shellFixture.run("core.settings.open", nil)
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.settle()
	note, ok := keyed(f.elementTree(), "core.sidebar.missing", "gone")
	if !ok {
		t.Fatalf("no missing note in %q", f.tester.Texts())
	}
	icon, gap := missingMetric(t, "miss-icon"), missingMetric(t, "miss-gap")
	text := textLeaf(f.shellFixture, "gone 플러그인이 없어 섹션 1개를 못 보여 준다.").Bounds
	if want := note.Bounds.X + icon + gap; math.Abs(float64(text.X-want)) > 0.5 {
		t.Errorf("the text of the note starts at x %v, not after the icon and the gap at %v", text.X, want)
	}
	if !hasPixel(f.shellFixture, note.Bounds, f.palette().Warn) {
		t.Errorf("no pixel of the note %+v has the warning color %v", note.Bounds, f.palette().Warn)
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
		f.sidebars.Draw(c, frame, layout.Rect{X: 10, Y: 20, W: 190, H: 480})
	}, 320, 520)
	if failed != nil {
		t.Fatal(failed)
	}
	if _, ok := keyed(tt.ElementTree(), "core.sidebar.status", "left"); ok {
		t.Fatalf("the window sidebar draws a status line; the texts are %q", tt.Texts())
	}
}
