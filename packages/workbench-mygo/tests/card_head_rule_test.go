// The header of a card draws its bottom rule in the line colour of the palette in every seam mode, as the design .card-h does (docs/design/settings-projects-plugins.html).
package workbench_test

import (
	"image/color"
	"testing"
)

// checkHeaderRule checks the colour at the middle of the bottom rule of the header of card against the line colour of the palette.
func checkHeaderRule(t *testing.T, f *shellFixture, card string) {
	t.Helper()
	header := f.box("core.card.header", card)
	f.settle()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	palette := f.palette()
	x, y := header.X+header.W/2, header.Y+header.H-float32(palette.BorderWidth)/2
	got := image.RGBAAt(int(x*scale), int(y*scale))
	line := palette.Line
	want := color.RGBA{R: line.R, G: line.G, B: line.B, A: line.A}
	if !closeTo(got, want, 2) {
		t.Fatalf("the rule under the header of %s at %v,%v is %v, want the line colour %v", card, x, y, got, want)
	}
}

func TestTheCardHeaderRuleIsTheLineColour(t *testing.T) {
	f, _ := surfaceShell(t)
	checkHeaderRule(t, f, f.tabbedCards()[0])
}

func TestTheCardHeaderRuleIsTheLineColourAtTheSeam(t *testing.T) {
	f := seamShell(t)
	checkHeaderRule(t, f.shellFixture, "card-8")
}
