package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// monoWidth is the width of the text in the UI mono font of the declaration at the chrome size name, as a plain tester lays it out.
func monoWidth(t *testing.T, text, size string) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	points, _ := declared.Metric(size)
	plain := ui.NewTester(func(c *ui.Context) {
		ui.Row(c).Children(func() { ui.Text(c, text).FontSize(float32(points)).Font(declared.ChromeValue("ui-mono-font")) })
	}, 1000, 100)
	node, ok := nodeLabeled(plain.ElementTree(), text)
	if !ok {
		t.Fatalf("no plain element of %q", text)
	}
	return node.Bounds.W
}

// fieldInk is the width of the drawn text inside a text field: from the first to the last column between its edges that holds a pixel
// other than the fill at the start of the field. The field lies inside the pane, since columns outside it hold pixels of other elements.
func fieldInk(f *shellFixture, box ui.Rect) float32 {
	f.t.Helper()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		f.t.Fatal("no pane of the settings tab")
	}
	if p := pane.Bounds; box.X < p.X || box.Y < p.Y || box.X+box.W > p.X+p.W || box.Y+box.H > p.Y+p.H {
		f.t.Fatalf("the field at %+v is not inside the pane at %+v", box, p)
	}
	img := f.tester.Image()
	scale := float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	pixel := func(x, y float32) [4]uint8 {
		c := img.RGBAAt(int(x*scale), int(y*scale))
		return [4]uint8{c.R, c.G, c.B, c.A}
	}
	// The fill is read at the start of the field, inside its padding: a text field puts its text at the start and a number at the end,
	// and both keep their start padding free of text.
	fill := pixel(box.X+3, box.Y+box.H/2)
	first, last := float32(-1), float32(-1)
	for x := box.X + 3; x < box.X+box.W-3; x += 0.5 {
		for y := box.Y + 4; y < box.Y+box.H-4; y += 0.5 {
			if pixel(x, y) != fill {
				if first < 0 {
					first = x
				}
				last = x
				break
			}
		}
	}
	if first < 0 {
		f.t.Fatalf("the field at %+v draws no text", box)
	}
	return last - first
}

// swatchNode returns the theme swatch of the theme name: the radio core.settings-tab.theme with the item theme:<name>, which shows its preview
// and its name as its children (settingsThemeSwatch, F1987-40.03).
func swatchNode(f *shellFixture, name string) (ui.ElementNode, bool) {
	return exposedNode(f.tester.ElementTree(), "core.settings-tab.theme", "theme:"+name)
}

// swatchNameInk is the width of the drawn name of the theme swatch labelled name: the swatch is one element, so the ink is read in the
// band of its name, the bottom line of the swatch inside its padding.
func swatchNameInk(f *shellFixture, name string) float32 {
	f.t.Helper()
	swatch, ok := swatchNode(f, name)
	if !ok {
		f.t.Fatalf("no swatch %s: %q", name, f.tester.Texts())
	}
	declared, err := workbench.Declared()
	if err != nil {
		f.t.Fatal(err)
	}
	padding, _ := declared.Metric("theme-swatch-pad")
	pad := float32(padding)
	box := swatch.Bounds
	top, bottom := box.Y+box.H-pad-14, box.Y+box.H-pad
	background := f.pixelOf(box.X+pad+1, bottom-1)
	first, last := float32(-1), float32(-1)
	for x := box.X + pad + 1; x < box.X+box.W-pad-1; x += 0.5 {
		for y := top; y < bottom; y += 0.5 {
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
		f.t.Fatalf("the swatch %s draws no name", name)
	}
	return last - first
}

// scrollToSwatch scrolls the pane of the settings tab until the theme swatch named name lies above the bottom edge of the pane. The pane clips
// what lies below that edge, where the footer of the tab begins, so a swatch of the theme row at the open position shows only its preview box
// and its name is not in the drawn pixels that a person sees.
func scrollToSwatch(f *shellFixture, name string) {
	f.t.Helper()
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		f.t.Fatal("no pane of the settings tab")
	}
	swatch, ok := swatchNode(f, name)
	if !ok {
		f.t.Fatalf("no swatch %s: %q", name, f.tester.Texts())
	}
	f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, swatch.Bounds.Y+swatch.Bounds.H-pane.Bounds.Y-pane.Bounds.H)
	f.settle()
}

// The settings tab draws in the UI mono font the texts that the web tab draws in it: the name of a theme, the hint of an option, the
// value in the number input of a Number and the text of an address field (docs/spec/settings.md#controls). The digits of the UI font
// share one advance but not one ink, so a 1 and an 8 have inks of one width only in the mono font.
func TestTheSettingsTabDrawsValuesInTheMonoFont(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Theme","label":"테마","key":"theme","default":"midnight"},`+
		`{"component":"Select","label":"모델","key":"model","default":"m1","values":[{"value":"m1","label":"One","hint":"iiiiiiii"},{"value":"m2","label":"Two"},{"value":"m3","label":"Three"},{"value":"m4","label":"Four"}]},`+
		`{"component":"Number","label":"개수","key":"count","default":1,"min":0,"max":9,"step":1,"unit":"개"},`+
		`{"component":"Number","label":"단계","key":"stage","default":8,"min":0,"max":9,"step":1,"unit":"개"},`+
		`{"component":"Text","label":"좁은 주소","key":"narrow","kind":"address","default":"https://iiiiiiii"},`+
		`{"component":"Text","label":"넓은 주소","key":"wide","kind":"address","default":"https://WWWWWWWW"}`)
	exact := func(what string, got, want float32) {
		if math.Abs(float64(got-want)) > 0.01 {
			t.Errorf("%s is %v wide; in the mono font it is %v", what, got, want)
		}
	}
	// The name of a theme is part of its swatch element, so its ink tells its font: the ink of each name is its width in the mono font,
	// less the side bearings of its first and last letters. In a proportional font slate, with its narrow l and t, is much narrower.
	for _, name := range []string{"slate", "ember"} {
		scrollToSwatch(f, name)
		if ink, want := swatchNameInk(f, name), monoWidth(t, name, "set-text-xs"); math.Abs(float64(ink-want)) > 2.5 {
			t.Errorf("the theme name %s draws %v wide; in the mono font it is %v", name, ink, want)
		}
	}
	// The last field, the wide address, ends below the bottom of the pane; the pane scrolls by that overflow, which shows every field.
	pane, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.pane", "")
	if !ok {
		t.Fatal("no pane of the settings tab")
	}
	last := f.box("core.settings-tab.text", "acme.wide")
	f.tester.Scroll(pane.Bounds.X+pane.Bounds.W/2, pane.Bounds.Y+pane.Bounds.H/2, 0, last.Y+last.H-pane.Bounds.Y-pane.Bounds.H)
	f.settle()
	one := fieldInk(f, f.box("core.settings-tab.number-value", "acme.count"))
	eight := fieldInk(f, f.box("core.settings-tab.number-value", "acme.stage"))
	if math.Abs(float64(one-eight)) > 1.5 {
		t.Errorf("the Number value 1 draws %v wide and 8 %v; the mono font draws them about equally wide", one, eight)
	}
	narrow := fieldInk(f, f.box("core.settings-tab.text", "acme.narrow"))
	wide := fieldInk(f, f.box("core.settings-tab.text", "acme.wide"))
	if math.Abs(float64(narrow-wide)) > 1 {
		t.Errorf("the address https://iiiiiiii draws %v wide and https://WWWWWWWW %v; the mono font draws them equally wide", narrow, wide)
	}
	f.click("core.settings-tab.choice", "acme.model")
	hint, ok := nodeLabeled(f.tester.ElementTree(), "iiiiiiii")
	if !ok {
		t.Fatalf("the open select shows no hint: %q", f.tester.Texts())
	}
	exact("the hint of an option", hint.Bounds.W, monoWidth(t, "iiiiiiii", "set-text-xs"))
}

// Every slider of the settings tab is the Slider of the component set: the range is the element core.settings-tab.set, as exposure.json
// lists the sliders, and its value is the editable number box core.settings-tab.number-value, on the workbench pages as on a plugin page
// (docs/spec/settings.md#controls).
func TestEverySliderIsTheSliderOfTheComponentSet(t *testing.T) {
	f := opened(t)
	for _, key := range []string{"gap", "radius"} {
		node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.set", key)
		if !ok || node.Role != ui.RoleSlider {
			t.Errorf("the slider %s is not the element core.settings-tab.set with the slider role: %+v", key, node)
		}
		if _, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.number-value", key); !ok {
			t.Errorf("the slider %s has no number box core.settings-tab.number-value", key)
		}
	}
}
