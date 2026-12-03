// The space strip is the design height of .ptabs (docs/design/settings-projects-plugins.html): the 22 point tab, 4 points of padding above and below it and the
// 1 point line under it, so the tab sits 4 points below the top of the strip and the line lies 30 points below that top.
package workbench_test

import (
	"image/color"
	"testing"
)

func TestTheSpaceStripIsTheDesignHeightAndTheTabSitsFourBelowItsTop(t *testing.T) {
	f := openedShell(t)
	id := f.host.projects[0]["spaces"].([]any)[0].(map[string]any)["id"].(string)
	bar := f.box("core.chrome.bar", "")
	top := bar.Y + bar.H
	tab := f.box("core.space-tab", id)
	if tab.H != 22 {
		t.Fatalf("the space tab is %v points high, want the design height 22", tab.H)
	}
	if got := tab.Y - top; got != 4 {
		t.Fatalf("the space tab sits %v points below the top of the strip, want the design padding 4", got)
	}
	f.settle()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	rule := f.palette().Line
	want := color.RGBA{R: rule.R, G: rule.G, B: rule.B, A: rule.A}
	// The line under the strip is the first pixel of the line colour (the design .ptabs rule) below its top, at a point left of the first tab.
	line := float32(-1)
	for py := int(top * scale); py < int((top+40)*scale); py++ {
		if closeTo(image.RGBAAt(int(2*scale), py), want, 2) {
			line = float32(py) / scale
			break
		}
	}
	if line < 0 {
		t.Fatalf("no line of the line colour lies under the space strip whose top is %v", top)
	}
	if got := line - top; got < 29.5 || got > 30.5 {
		t.Fatalf("the line under the space strip lies %v points below its top, want 30 (tab 22 + 2 x 4 + line 1 = 31 points high)", got)
	}
}
