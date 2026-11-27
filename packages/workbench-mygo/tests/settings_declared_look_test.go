package workbench_test

import (
	"image/color"
	"math"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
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

// A declared section draws its rows in the box of the design: a row label starts the edge and set-row-pad-x after the start of the
// pane content, one edge line stands between two rows, and the section label is in the text color (docs/spec/settings.md#pages).
func TestADeclaredSectionDrawsItsRowsInABox(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Toggle","label":"WWWWWWWW","key":"wide","default":false},`+
		`{"component":"Toggle","label":"MMMMMMMM","key":"more","default":false}`)
	palette := f.palette()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-row-pad-x")
	paneX, _ := declared.Metric("set-pane-pad-x")
	border := float64(palette.BorderWidth)
	pane := f.box("core.settings-tab.pane", "")
	first, _ := f.tester.Find("WWWWWWWW")
	if got := float64(first.X - pane.X); math.Abs(got-(paneX+border+padX)) > 0.5 {
		t.Fatalf("the row label starts %v after the pane; want the pane padding %v, the edge %v and set-row-pad-x %v", got, paneX, border, padX)
	}
	near := func(a, b color.RGBA, by int) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < by && int(y)-int(x) < by }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	edge := opaque(palette.Edge)
	top, bottom := f.box("core.settings-tab.set", "acme.wide"), f.box("core.settings-tab.set", "acme.more")
	line := false
	for y := top.Y + top.H; y < bottom.Y; y += 0.5 {
		if near(f.pixelOf(first.X, y), edge, 4) {
			line = true
		}
	}
	if !line {
		t.Fatalf("no edge line stands between the two rows of the section")
	}
	fg := opaque(palette.Fg)
	label, ok := f.tester.Find("S")
	if !ok {
		t.Fatalf("the section label S is not drawn: %q", f.tester.Texts())
	}
	for y := label.Y; y < label.Y+label.H; y += 0.5 {
		for x := label.X; x < label.X+label.W; x += 0.5 {
			if near(f.pixelOf(x, y), fg, 24) {
				return
			}
		}
	}
	t.Fatalf("no pixel of the section label S is the text color %v", fg)
}
