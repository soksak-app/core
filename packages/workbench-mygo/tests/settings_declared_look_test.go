package workbench_test

import (
	"image/color"
	"testing"
)

// The settings tab draws its text in the UI font of the declaration, a proportional font, so a row label of narrow letters is narrower
// than one of wide letters (docs/spec/settings.md#pages).
func TestTheSettingsTabDrawsItsTextInTheUIFont(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"iiiiiiii","key":"narrow","default":false},`+
		`{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	narrow, wide := inkWidth(t, f, "iiiiiiii"), inkWidth(t, f, "WWWWWWWW")
	if wide < 2*narrow {
		t.Fatalf("the ink of the label of wide letters is %v wide and the one of narrow letters %v; a proportional font draws the wide one at least twice as wide", wide, narrow)
	}
}

// inkWidth is the width of the drawn letters of the text: from the first to the last column of its box that holds a pixel other than the
// background at the start of the box.
func inkWidth(t *testing.T, f *shellFixture, text string) float32 {
	t.Helper()
	box, ok := f.tester.Find(text)
	if !ok {
		t.Fatalf("the text %s is not drawn: %q", text, f.tester.Texts())
	}
	background := f.pixelOf(box.X, box.Y)
	first, last := float32(-1), float32(-1)
	for x := box.X; x < box.X+box.W; x += 0.5 {
		for y := box.Y; y < box.Y+box.H; y += 0.5 {
			if f.pixelOf(x, y) != background {
				if first < 0 {
					first = x
				}
				last = x
				break
			}
		}
	}
	if first < 0 {
		t.Fatalf("the text %s draws no pixel", text)
	}
	return last - first
}

// A row label is drawn in the text color, as the label of the design (docs/spec/settings.md#pages).
func TestARowLabelIsDrawnInTheTextColor(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false}`)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg := themeToken(t, "midnight", "dark", "fg")
	label, ok := f.tester.Find("WWWWWWWW")
	if !ok {
		t.Fatalf("the label is not drawn: %q", f.tester.Texts())
	}
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 24 && int(y)-int(x) < 24 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	for y := label.Y; y < label.Y+label.H; y++ {
		for x := label.X; x < label.X+label.W; x++ {
			if near(f.pixelOf(x, y), fg) {
				return
			}
		}
	}
	t.Fatalf("no pixel of the label WWWWWWWW is the text color %v", fg)
}
