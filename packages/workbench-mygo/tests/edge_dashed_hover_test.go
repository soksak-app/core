package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// edgeLineRows counts, down the first device columns of the edge button, the rows whose line is the token rail and those whose line
// is not: a solid border is rail on every row, a dashed border leaves gaps between its dashes.
func edgeLineRows(f *shellFixture, node ui.Rect, rail [3]uint8) (lined, gaps int) {
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	left := int(node.X * scale)
	// The rows of the corners are left out: the radius r-2 bends the line there.
	top, bottom := int((node.Y+8)*scale), int((node.Y+node.H-8)*scale)
	for y := top; y < bottom; y++ {
		on := false
		for x := left; x < left+3; x++ {
			c := image.RGBAAt(x, y)
			d := func(a, b uint8) bool { return int(a)-int(b) <= 24 && int(b)-int(a) <= 24 }
			if d(c.R, rail[0]) && d(c.G, rail[1]) && d(c.B, rail[2]) {
				on = true
			}
		}
		if on {
			lined++
		} else {
			gaps++
		}
	}
	return lined, gaps
}

// TestTheHoveredEdgeButtonDrawsADashedRailBorder: the edge button of a hidden side draws its border in rail, dashed, while the pointer
// is on it, as the design draws .edge with a dashed border that .edge:hover colors (docs/design/settings-projects-plugins.html, lines
// 77 and 79). The right edge is used.
func TestTheHoveredEdgeButtonDrawsADashedRailBorder(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"right": false}, "scope": "common"})
	window := f.tester.ElementTree()[0].Bounds
	f.tester.Move(window.W/2, 400)
	f.settle()
	edge := element(t, f.tester, "core.sidebar.edge", "right")
	f.tester.Move(edge.Bounds.X+edge.Bounds.W/2, edge.Bounds.Y+edge.Bounds.H/2)
	f.settle()
	hovered := element(t, f.tester, "core.sidebar.edge", "right").Bounds
	rail := themeToken(t, "midnight", "dark", "rail")
	lined, gaps := edgeLineRows(f, hovered, [3]uint8{rail.R, rail.G, rail.B})
	if lined == 0 {
		t.Fatalf("the hovered edge button draws no rail %v line", rail)
	}
	if gaps == 0 {
		t.Fatalf("the hovered edge button draws a solid rail line over %d rows, want dashes with gaps", lined)
	}
}
