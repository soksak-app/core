// The header of a card begins with the accent dot cardHeadDot of the components spec, of the step u-3 (6 points) in the accent colour, as the
// design .card-h draws it (docs/design/settings-projects-plugins.html); no chrome metric declares its size.
package workbench_test

import (
	"image/color"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheCardHeaderBeginsWithTheSixPointAccentDot(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := declared.Metric("card-head-dot"); ok {
		t.Fatal("a chrome metric card-head-dot is declared beside the step of the spec")
	}
	size, ok := declared.Metric("u-3")
	if !ok || size != 6 {
		t.Fatalf("the step u-3 is %v (declared %v), want 6", size, ok)
	}
	pad, ok := declared.Metric("card-head-pad")
	if !ok {
		t.Fatal("the chrome metric card-head-pad is not declared")
	}
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	card := f.tabbedCards()[0]
	header := f.box("core.card.header", card)
	f.settle()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	// The centre of the dot: the side padding, then half of the dot, at the middle of the header height.
	x, y := header.X+float32(pad)+float32(size)/2, header.Y+header.H/2
	got := image.RGBAAt(int(x*scale), int(y*scale))
	rail := f.palette().Rail
	accent := color.RGBA{R: rail.R, G: rail.G, B: rail.B, A: rail.A}
	if !closeTo(got, accent, 2) {
		t.Fatalf("the centre of the dot at %v,%v is %v, want the accent %v", x, y, got, accent)
	}
}
