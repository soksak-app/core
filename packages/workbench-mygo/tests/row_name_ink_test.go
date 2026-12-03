package workbench_test

import (
	"testing"
)

// rowNameInk returns the ink box, in DIPs, of the name of the project row item: the first run of text to the right of the mark,
// on the top half of the row, before the open badge. Runs split at a gap of 4 DIPs, wider than any gap between letters. The background is the pixel at the top edge of the row, in its middle.
func rowNameInk(t *testing.T, f *shellFixture, item string) (x0, y0, x1, y1 float32) {
	t.Helper()
	// The element core.home.open is the name button; the row that holds it gives the band of the name and the background.
	row, ok := parentOf(f.tester.ElementTree(), exposedNodeOf(f, "core.home.open", item).ID)
	if !ok {
		t.Fatalf("the name button of %s has no row", item)
	}
	mark, found := f.tester.Find("A")
	if !found {
		t.Fatalf("the row of %s shows no mark letter", item)
	}
	img := f.tester.Image()
	scale := float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	bg := img.RGBAAt(int((row.Bounds.X+row.Bounds.W/2)*scale), int((row.Bounds.Y+1)*scale))
	ink := func(px, py int) bool {
		c := img.RGBAAt(px, py)
		diff := func(a, b uint8) int {
			if a > b {
				return int(a - b)
			}
			return int(b - a)
		}
		return diff(c.R, bg.R)+diff(c.G, bg.G)+diff(c.B, bg.B) > 90
	}
	left := int((mark.X + mark.W + 12) * scale)
	top, bottom := int(row.Bounds.Y*scale), int((row.Bounds.Y+row.Bounds.H/2)*scale)
	right := int((row.Bounds.X + row.Bounds.W) * scale)
	gap := int(4 * scale)
	runStart, runEnd, last := -1, -1, -1000
	for px := left; px < right; px++ {
		any := false
		for py := top; py < bottom && !any; py++ {
			any = ink(px, py)
		}
		if !any {
			continue
		}
		if runStart < 0 {
			runStart = px
		} else if px-last > gap {
			break
		}
		runEnd, last = px, px
	}
	if runStart < 0 {
		t.Fatalf("the row of %s shows no ink for its name", item)
	}
	minY, maxY := bottom, top
	for px := runStart; px <= runEnd; px++ {
		for py := top; py < bottom; py++ {
			if ink(px, py) {
				minY, maxY = min(minY, py), max(maxY, py)
			}
		}
	}
	return float32(runStart) / scale, float32(minY) / scale, float32(runEnd+1) / scale, float32(maxY+1) / scale
}

// The name of a project row is 13 points at weight 600, as the design's row name is (docs/design/settings-projects-plugins.html, .ln-name button: 13px,
// weight 600). Measured on the frame of the home, its ink is 38 points wide at that size and weight, and the test allows one point.
func TestTheHomeRowNameInkIsThirteenPointsSemibold(t *testing.T) {
	f, first, _ := homeOfTwoProjects(t)
	x0, y0, x1, y1 := rowNameInk(t, f, first)
	if width := x1 - x0; width < 37 || width > 39 {
		t.Fatalf("the name of the row ink is %.2f wide (x %.2f to %.2f, y %.2f to %.2f), want 38 for 13 points at weight 600", width, x0, x1, y0, y1)
	}
}
