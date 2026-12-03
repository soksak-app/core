// The name of a group card in its header is drawn in the token fg2, as the card header of the design draws its text (docs/design/settings-projects-plugins.html, .card-h).
package workbench_test

import "testing"

func TestTheGroupNameInItsHeaderIsTheFg2Token(t *testing.T) {
	f := groupedShell(t)
	f.run(t, "core.settings.theme", `{"name":"midnight","mode":"dark"}`)
	f.settle()
	name := f.box("core.group.name", "card-2")
	fg, fg2 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg2")
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	drawnFg2, drawnFg := 0, 0
	for y := name.Y; y < name.Y+name.H; y++ {
		for x := name.X; x < name.X+name.W; x++ {
			pixel := image.RGBAAt(int(x*scale), int(y*scale))
			if closeTo(pixel, fg2, 2) {
				drawnFg2++
			}
			if closeTo(pixel, fg, 2) {
				drawnFg++
			}
		}
	}
	if drawnFg2 == 0 || drawnFg > 0 {
		t.Fatalf("the group name draws fg2 %v: %d pixels, fg %v: %d pixels; want fg2 only", fg2, drawnFg2, fg, drawnFg)
	}
}
