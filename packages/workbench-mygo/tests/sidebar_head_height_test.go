package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// A window sidebar is a card, so its head is the head of a card: its row is head-h high with no space below it, and the set starts
// below it (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheWindowSidebarHeadIsTheHeightOfACardHead(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	headH := float32(declared.ChromeNumber("head-h", "px"))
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
	// Bounds are relative to the box that the sidebar draws in. The set starts right below the head; the missing plugin of the set,
	// gone.section, is a notice and takes no room in the sidebar (docs/spec/plugins.md#missing-plugins).
	if set := element(t, tt, "core.sidebar", "left").Bounds; set.Y != headH {
		t.Fatalf("the set of the window sidebar starts %v below its top, want the card head height %v", set.Y, headH)
	}
	// The element core.sidebar.head is the head row, which a check compares with the head of the card beside it
	// (packages/workbench/exposure.json).
	if head := element(t, tt, "core.sidebar.head", "left").Bounds; head.Y != 0 || head.H != headH || head.W != 190 {
		t.Fatalf("the element core.sidebar.head is %+v, want the head row 190 wide and %v high at the top", head, headH)
	}
}

// The items of the head of a window sidebar are the design gap apart: the order badge, the set name and the layout word follow each
// other at sidebar-head-gap (docs/design/settings-projects-plugins.html, .sb-h gap 6px).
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
		frameSidebar(c, 190, 480, func(c *ui.Context, shown bool) {
			f.sidebars.Draw(c, frame, layout.Rect{X: 10, Y: 20, W: 190, H: 480}, shown)
		})
	}, 320, 520)
	if failed != nil {
		t.Fatal(failed)
	}
	number := orderBadge(t, tt, "left").Bounds
	name, ok := tt.Find("탐색기")
	if !ok {
		t.Fatal("the set name of the left head is not drawn")
	}
	if got := name.X - (number.X + number.W); got < gap-1 || got > gap+1 {
		t.Fatalf("the order badge and the set name of the head are %v apart, want the design gap %v", got, gap)
	}
}

// The head of a window sidebar draws no line below it: the design .sb-h has no border (docs/design/settings-projects-plugins.html;
// docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheWindowSidebarHeadDrawsNoLineBelowIt(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	band := float32(declared.ChromeNumber("head-h", "px"))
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
	image := tt.Image()
	scale := float32(image.Bounds().Dx()) / 320
	pixel := func(x, y float32) [4]uint8 {
		c := image.RGBAAt(int(x*scale), int(y*scale))
		return [4]uint8{c.R, c.G, c.B, c.A}
	}
	// The tester draws the sidebar at the top of its box. The last pixel row of the band and a row of the space above it show the same
	// background where the head holds no text.
	x := float32(150)
	if last, space := pixel(x, band-0.5), pixel(x, band-3); last != space {
		t.Fatalf("the last row of the head band is %v and its space above is %v; the head draws a line below it", last, space)
	}
}
