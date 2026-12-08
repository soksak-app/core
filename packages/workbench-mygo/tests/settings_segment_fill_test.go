package workbench_test

import (
	"image/color"
	"testing"
)

// The chosen segment of a Segmented fills with acc-soft, as .set-segmented__b[data-on="true"] of packages/workbench/settings.css and of
// the design canvas: read just inside its start, where its label and its ring do not reach, it is acc-soft over the page fill of its
// box, read in the padding of the box just above it.
func TestTheChosenSegmentFillsWithAccSoft(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	now, ok := f.settingValues()["focusInd"].(string)
	if !ok {
		t.Fatalf("the setting focusInd is %v, not a text", f.settingValues()["focusInd"])
	}
	// The Segmented of focusInd lies at the bottom edge of the window at the open position of the pane, and a point outside the frame
	// reads as {0 0 0 0}, so the pane is scrolled until the Segmented lies a row above its bottom edge.
	pane := f.box("core.settings-tab.pane", "")
	segmented := f.box("core.settings-tab.segmented", "focusInd")
	if below := segmented.Y + segmented.H + segmented.H - (pane.Y + pane.H); below > 0 {
		f.tester.Scroll(pane.X+pane.W/2, pane.Y+pane.H/2, 0, below)
		f.settle()
	}
	box := f.box("core.settings-tab.choice", "focusInd:"+now)
	if image := f.tester.Image().Bounds(); box.Y+box.H > float32(image.Dy())*f.tester.ElementTree()[0].Bounds.W/float32(image.Dx()) {
		t.Fatalf("the chosen segment focusInd:%s at %v lies below the frame", now, box)
	}
	base := f.pixelOf(box.X+box.W/2, box.Y-1)
	soft := f.palette().AccSoft
	want := dimmed(base, color.RGBA{soft.R, soft.G, soft.B, 255}, float32(soft.A)/255)
	if got := f.pixelOf(box.X+3, box.Y+box.H/2); !near(got, want) {
		t.Fatalf("the chosen segment focusInd:%s draws %v, want %v: acc-soft %v over %v", now, got, want, soft, base)
	}
}
