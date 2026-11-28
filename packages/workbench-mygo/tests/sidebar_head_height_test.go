package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The head of a window sidebar is the design .sb-h: its row is sidebar-head-min-h high, and the space below it is sidebar-head-margin,
// so the set starts below both (settings-36 11.html, .sb-h; docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheWindowSidebarHeadIsTheDesignHeightWithItsSpaceBelow(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	headH := float32(declared.ChromeNumber("sidebar-head-min-h", "px"))
	space := float32(declared.ChromeNumber("sidebar-head-margin", "px"))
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
	// Bounds are relative to the box that the sidebar draws in. The set sits below the head and its space, and below the missing note of
	// gone.section with its margin space-2, which the sidebar draws above its sections (docs/spec/plugins.md#missing-plugins).
	note := element(t, tt, "core.sidebar.missing", "left:gone").Bounds
	margin := float32(declared.ChromeNumber("space-2", "px"))
	if note.Y != headH+space {
		t.Fatalf("the missing note of the window sidebar starts %v below its top, want the head height %v and its space %v", note.Y, headH, space)
	}
	set := element(t, tt, "core.sidebar", "left").Bounds
	if want := note.Y + note.H + margin; set.Y != want {
		t.Fatalf("the set of the window sidebar starts %v below its top, want %v", set.Y, want)
	}
}

// The items of the head of a window sidebar are the design gap apart: the order badge, the set name and the layout word follow each
// other at sidebar-head-gap (settings-36 11.html, .sb-h gap 6px).
func TestTheWindowSidebarHeadItemsAreTheDesignGapApart(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	gap := float32(declared.ChromeNumber("sidebar-head-gap", "px"))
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
	number := element(t, tt, "core.sidebar.head", "left").Bounds
	name, ok := tt.Find("탐색기")
	if !ok {
		t.Fatal("the set name of the left head is not drawn")
	}
	if got := name.X - (number.X + number.W); got < gap-1 || got > gap+1 {
		t.Fatalf("the order badge and the set name of the head are %v apart, want the design gap %v", got, gap)
	}
}
