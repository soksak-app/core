package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// disabledRowShell opens the settings page with the memory saver off and the project scope, which disables the global
// controls, as the design does: each disabled control dims itself at its own opacity, and its row is not dimmed.
func disabledRowShell(t *testing.T, page string) *shellFixture {
	t.Helper()
	project := storedProject(tab("tab-aaaaaa", "other"))
	stored := &storedHost{projects: []map[string]any{project}, common: map[string]any{"memorySaver": false}}
	f := newTabShell(t, stored)
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": page})
	f.tester.SetSize(1200, 3200)
	f.settle()
	return f.shellFixture
}

// dimmed is the color of an element at opacity share drawn over base: the value of a disabled element over its row.
func dimmed(base color.RGBA, top color.RGBA, share float32) color.RGBA {
	mix := func(from, to uint8) uint8 { return uint8(float32(from)*(1-share) + float32(to)*share + 0.5) }
	return color.RGBA{mix(base.R, top.R), mix(base.G, top.G), mix(base.B, top.B), 255}
}

// point is the probe of a control: a point inside the control and a point of the row it is drawn over, read from the box of the control.
type point func(box ui.Rect) (x, y float32)

// assertDisabledAt compares the pixel inside the control in the project scope with the pixel of the enabled control at the same
// point, drawn over the row at the row point, so the disabled control must hold its enabled color at the share of its opacity
// (docs/spec/settings.md#scope-of-a-control).
func assertDisabledAt(t *testing.T, f *shellFixture, name, item string, share float32, inside, row point) {
	t.Helper()
	// The enabled pixels are read before the scope changes, so the row is read undimmed.
	box := f.box(name, item)
	x, y := inside(box)
	enabled := f.pixelOf(x, y)
	bx, by := row(box)
	base := f.pixelOf(bx, by)
	f.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	f.settle()
	box = f.box(name, item)
	x, y = inside(box)
	want := dimmed(base, enabled, share)
	if got := f.pixelOf(x, y); !near(got, want) {
		t.Fatalf("the disabled %s %q draws %v, want %v: its enabled color %v at opacity %v over %v", name, item, got, want, enabled, share, base)
	}
}

// middle is the center of the box and above is a point of the row just over its top edge.
var (
	toggleTrack = func(box ui.Rect) (float32, float32) { return box.X + box.W/2, box.Y + 1.5 }
	toggleRow   = func(box ui.Rect) (float32, float32) { return box.X - 6, box.Y + box.H/2 }
	buttonBody  = func(box ui.Rect) (float32, float32) { return box.X + box.W*0.2, box.Y + box.H/2 }
	buttonRow   = func(box ui.Rect) (float32, float32) { return box.X + box.W/2, box.Y - 3 }
	// selectEdge is the left border of a select at its middle: the select of a global row narrows for the badge Global only in the project
	// scope while its left edge stays, so the border is the one point of the select that both scopes draw at the same place.
	selectEdge = func(box ui.Rect) (float32, float32) { return box.X + 0.5, box.Y + box.H/2 }
)

// A disabled Toggle draws at the disabled opacity of the settings, .set-toggle:disabled.
func TestADisabledToggleDrawsAtTheDisabledOpacityOfItsRow(t *testing.T) {
	f := disabledRowShell(t, "behavior")
	assertDisabledAt(t, f, "core.settings-tab.set", "memorySaver", 0.45, toggleTrack, toggleRow)
}

// A disabled Button draws at the disabled opacity of the settings, .set-btn:disabled, not at the half that its row takes.
func TestADisabledButtonDrawsAtTheDisabledOpacityOfItsRow(t *testing.T) {
	f := disabledRowShell(t, "workspace")
	assertDisabledAt(t, f, "core.settings-tab.choose-folder", "projectsFolder", 0.45, buttonBody, buttonRow)
}

// A disabled Select draws at the disabled opacity of an input, .set-select:disabled (set-input-disabled-opacity 0.5).
func TestADisabledSelectDrawsAtTheDisabledInputOpacity(t *testing.T) {
	f := disabledRowShell(t, "behavior")
	assertDisabledAt(t, f, "core.settings-tab.choice", "language", 0.5, selectEdge, buttonRow)
}

// A disabled Segmented dims each of its segments at the disabled opacity of an input, .set-segmented__b:disabled
// (set-input-disabled-opacity 0.5), while its box keeps its fill: the chosen segment of the global choice toastStyle, read just inside its
// start where its label does not reach, draws its enabled fill at that share over the box, read in the padding of the box over it.
func TestADisabledSegmentedDrawsItsSegmentsAtTheDisabledInputOpacity(t *testing.T) {
	f := disabledRowShell(t, "behavior")
	now, ok := f.settingValues()["toastStyle"].(string)
	if !ok {
		t.Fatalf("the setting toastStyle is %v, not a text", f.settingValues()["toastStyle"])
	}
	segmentStart := func(box ui.Rect) (float32, float32) { return box.X + 3, box.Y + box.H/2 }
	boxPadding := func(box ui.Rect) (float32, float32) { return box.X + box.W/2, box.Y - 1 }
	assertDisabledAt(t, f, "core.settings-tab.choice", "toastStyle:"+now, 0.5, segmentStart, boxPadding)
}
