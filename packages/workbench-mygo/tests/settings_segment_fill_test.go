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
	box := f.box("core.settings-tab.choice", "focusInd:"+now)
	base := f.pixelOf(box.X+box.W/2, box.Y-1)
	soft := f.palette().AccSoft
	want := dimmed(base, color.RGBA{soft.R, soft.G, soft.B, 255}, float32(soft.A)/255)
	if got := f.pixelOf(box.X+3, box.Y+box.H/2); !near(got, want) {
		t.Fatalf("the chosen segment focusInd:%s draws %v, want %v: acc-soft %v over %v", now, got, want, soft, base)
	}
}
