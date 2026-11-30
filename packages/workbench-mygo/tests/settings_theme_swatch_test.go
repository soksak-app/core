package workbench_test

import (
	"math"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The swatch of the chosen theme has the rail color frame and the chip-on fill of the rail at chip-on-mix, and its two cards stand one theme-pair-gap (4 points) apart on the bg of the
// preview box. The preview takes its geometry from the design's theme tokens, not from the shape of each theme (docs/spec/settings.md#controls).
func TestTheThemeSwatchDrawsTheDesignFrameAndPairGap(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Theme","label":"테마","key":"theme","default":"midnight"}`)
	f.settle()
	revealElement(f, "core.settings-tab.theme", "theme:midnight")
	swatch, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.theme", "theme:midnight")
	if !ok {
		t.Fatalf("no swatch of midnight: %q", f.tester.Texts())
	}
	rail := themeToken(t, "midnight", "dark", "rail")
	card := themeToken(t, "midnight", "dark", "card")
	bg := themeToken(t, "midnight", "dark", "bg")
	b := swatch.Bounds
	frameFound := false
	for y := b.Y; y < b.Y+2; y += 0.5 {
		if f.pixelOf(b.X+b.W/2, y) == rail {
			frameFound = true
			break
		}
	}
	// The gap is the run of exact bg pixels between the fill of the first card and the fill of the second on the middle row of the box;
	// the 1 point border of each card lies outside its fill, so the edge pixels at both ends are skipped.
	row := b.Y + 4 + 19
	gap, seenCard, run := float32(0), false, float32(0)
	for x := b.X + 6; x < b.X+b.W-6; x += 0.5 {
		switch f.pixelOf(x, row) {
		case card:
			if seenCard && run > 0 {
				gap = run
			}
			seenCard, run = true, 0
		case bg:
			if seenCard {
				run += 0.5
			}
		}
	}
	// The chosen swatch fills its inside with the rail at chip-on-mix over the page behind it (.set-theme[aria-checked] background chip-on).
	under := f.pixelOf(b.X-4, b.Y+b.H/2)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := float32(declared.ChromeNumber("chip-on-mix", "%")) / 100
	wantFill := [3]float32{float32(rail.R)*share + float32(under.R)*(1-share), float32(rail.G)*share + float32(under.G)*(1-share), float32(rail.B)*share + float32(under.B)*(1-share)}
	got := f.pixelOf(b.X+2, b.Y+b.H/2)
	if math.Abs(float64(got.R)-float64(wantFill[0])) > 2 || math.Abs(float64(got.G)-float64(wantFill[1])) > 2 || math.Abs(float64(got.B)-float64(wantFill[2])) > 2 {
		t.Errorf("the chosen swatch fill is %v, want the rail at chip-on-mix over the page %v", got, wantFill)
	}
	if !frameFound {
		t.Errorf("the frame of the chosen swatch is not the rail color %v", rail)
	}
	if gap != 4 {
		t.Errorf("the pair gap of the preview is %v points, want theme-pair-gap 4", gap)
	}
}
