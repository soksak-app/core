package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// edgeSample is the colour of each pixel of the edge rectangle, in row order.
func edgeSample(f *shellFixture, node ui.ElementNode) []color.RGBA {
	var out []color.RGBA
	for y := node.Bounds.Y; y < node.Bounds.Y+node.Bounds.H; y++ {
		for x := node.Bounds.X; x < node.Bounds.X+node.Bounds.W; x++ {
			out = append(out, f.pixelOf(x, y))
		}
	}
	return out
}

// edgeLabelPixels counts the pixels that the edge button drew: the pixels that differ from the sample of the edge without its button,
// and lie within 12 of the colour token. Caption glyphs are anti-aliased, so no stroke pixel holds the token exactly.
func edgeLabelPixels(base, drawn []color.RGBA, token color.RGBA) int {
	count := 0
	for i := range drawn {
		if drawn[i] != base[i] && closeTo(drawn[i], token, 12) {
			count++
		}
	}
	return count
}

// TestTheEdgeLabelDrawsFg3AtRestAndFgWhenHovered: the edge button of a hidden side shows while the pointer is in the content area, and
// its label is fg3 there; the label is fg while the pointer is on the button (docs/design/settings-projects-plugins.html, .area:hover .edge and .edge:hover).
// The right edge is used.
func TestTheEdgeLabelDrawsFg3AtRestAndFgWhenHovered(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"right": false}, "scope": "common"})
	window := f.tester.ElementTree()[0].Bounds
	fg, fg3 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg3")

	// The content area is hovered and the button is not: the button shows at rest, and its rectangle is read here.
	f.tester.Move(window.W/2, 400)
	f.settle()
	edge := element(t, f.tester, "core.sidebar.edge", "right")
	rest := edgeSample(f, edge)

	// The pointer leaves the content area: no button is drawn, and the same rectangle is the baseline.
	f.tester.Move(window.W/2, 4)
	f.settle()
	base := edgeSample(f, edge)
	if n := edgeLabelPixels(base, rest, fg3); n == 0 {
		t.Fatalf("the edge label draws no fg3 %v pixel at rest", fg3)
	}
	if n := edgeLabelPixels(base, rest, fg); n > 0 {
		t.Fatalf("the edge label draws %d fg %v pixels at rest, want fg3 only", n, fg)
	}

	// The pointer on the button: the label is fg.
	f.tester.Move(edge.Bounds.X+edge.Bounds.W/2, edge.Bounds.Y+edge.Bounds.H/2)
	f.settle()
	hovered := edgeSample(f, element(t, f.tester, "core.sidebar.edge", "right"))
	if n := edgeLabelPixels(base, hovered, fg); n == 0 {
		t.Fatalf("the hovered edge label draws no fg %v pixel", fg)
	}
}
