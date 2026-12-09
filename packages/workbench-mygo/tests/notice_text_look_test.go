package workbench_test

import (
	"image/color"
	"regexp"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// deepestText returns the deepest node under nodes whose text is text: a row holds the texts of its children, so the row of the head is
// the notice title too, and only the text element itself carries the size and the weight of the text.
func deepestText(nodes []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if found, ok := deepestText(node.Children, text); ok {
			return found, true
		}
		if node.Text == text {
			return node, true
		}
	}
	return ui.ElementNode{}, false
}

// inside reports whether the box r lies inside the box of the node.
func inside(r ui.Rect, node ui.ElementNode) bool {
	b := node.Bounds
	return r.X >= b.X && r.Y >= b.Y && r.X+r.W <= b.X+b.W && r.Y+r.H <= b.Y+b.H
}

// The texts of the open notice center draw the look of the page (packages/workbench/app.css). The element tree holds the texts outside
// an entry, so the title of the head (.notice-center__head strong: notice-title-size, weight 650), the label of a group
// (.notice-center__label: the caption size, weight 650, fg3) and the rule of the foot (.notice-center__foot: the caption size) are read
// from their nodes. An entry is one press target, whose texts the element tree folds into its own text, so its texts are read from the
// boxes that the frame shows them in: the time (.notice-center__side time) is one line in the mono font at notice-src-size, as wide as
// the page measures it, in fg3; the source chip (.notice-center__source) is its text in the mono font at notice-src-size in fg2, on the
// bg4 fill of its padding; and the text of the entry (.notice-center__text) draws in fg2 above the chip. The size and the weight of the title of an
// entry and the size of its text wrap in the width of the entry, so their boxes do not tell them, and the capture checks them.
func TestTheNoticeCenterTextsDrawTheLookOfThePage(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	// The center is open before the notice is added, so no toast shows the texts of the notice (docs/spec/notifications.md#toasts).
	f.click("core.chrome.notices", "")
	f.settle()
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown", "text": "Body of the notice"}); err != nil {
		t.Fatal(err)
	}
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the chrome metric %s is not declared", name)
		}
		return float32(value)
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	mono, ok := catalog.FontStack("mono-system")
	if !ok {
		t.Fatal("the font catalog has no mono-system")
	}
	size := float32(status[map[string]any](t, f.shellFixture, "core.settings")["values"].(map[string]any)["size"].(float64))
	atSize := func(name string) float32 { return size * metric(name) / metric("text-base") }
	palette := f.palette()
	panel, ok := exposedNode(f.tester.ElementTree(), "core.notices.panel", "")
	if !ok {
		t.Fatal("the notice center is not open")
	}

	// The texts outside an entry, read from their nodes.
	for _, c := range []struct {
		what, text string
		size       float32
		weight     int
		color      *ui.Color
	}{
		{"the title of the head", "알림", metric("notice-title-size"), 650, nil},
		{"the label of the group", "오늘", atSize("text-caption-at-base"), 650, &palette.Fg3},
		{"the rule of the foot", "오류는 지울 때까지, 나머지는 7일 동안 남는다", atSize("text-caption-at-base"), 0, nil},
	} {
		node, ok := deepestText(panel.Children, c.text)
		if !ok {
			t.Fatalf("the notice center has no element of the text %q", c.text)
		}
		if node.FontSize < c.size-0.01 || node.FontSize > c.size+0.01 {
			t.Errorf("%s is %v points, the page draws %v", c.what, node.FontSize, c.size)
		}
		if c.weight != 0 && node.FontWeight != c.weight {
			t.Errorf("%s has weight %d, the page draws %d", c.what, node.FontWeight, c.weight)
		}
		if c.color != nil && countNear(f.shellFixture, node, *c.color) == 0 {
			t.Errorf("%s draws no pixel of %v", c.what, *c.color)
		}
	}

	// The texts of the entry, read from the boxes of the frame inside the center.
	box := func(text string) ui.ElementNode {
		t.Helper()
		r, ok := f.tester.Find(text)
		if !ok || !inside(r, panel) {
			t.Fatalf("the notice center shows no box of the text %q (found %v at %v)", text, ok, r)
		}
		return ui.ElementNode{Bounds: r}
	}
	width := func(text, font string, size float32) float32 {
		var w float32
		ui.NewTester(func(c *ui.Context) {
			w, _ = c.MeasureText(0, ui.Span{Text: text, Font: font, Size: size, Weight: 400})
		}, 400, 300).Frame()
		return w
	}
	var at string
	for _, text := range f.tester.Texts() {
		if regexp.MustCompile(`^\d\d:\d\d$`).MatchString(text) {
			at = text
		}
	}
	if at == "" {
		t.Fatalf("the notice center shows no time; the texts are %q", f.tester.Texts())
	}
	srcSize := metric("notice-src-size")
	for _, c := range []struct {
		what, text string
		color      ui.Color
	}{
		{"the time of the entry", at, palette.Fg3},
		{"the source chip of the entry", "tab-aaaaaa", palette.Fg2},
	} {
		node := box(c.text)
		if want := width(c.text, mono, srcSize); node.Bounds.W < want-0.5 || node.Bounds.W > want+0.5 {
			t.Errorf("%s is %v points wide, the page draws it %v wide in the mono font at %v points", c.what, node.Bounds.W, want, srcSize)
		}
		if countNear(f.shellFixture, node, c.color) == 0 {
			t.Errorf("%s draws no pixel of %v", c.what, c.color)
		}
	}
	chip := box("tab-aaaaaa").Bounds
	// The chip pads its text with the padding u-0 u-3 of its spec, so a point just before the text lies on its fill.
	if fill := f.pixelOf(chip.X-1.5, chip.Y+chip.H/2); !sameAs(fill, palette.Bg4) {
		t.Errorf("the padding of the source chip draws %v, the page fills it with bg4 %v", fill, palette.Bg4)
	}
	// The text of the entry is shown by the status line of its card too, which the frame lists before the center, so its box is not
	// found by its text. It is read in the part of the entry between its top and the source chip, from the start of the chip to the
	// time, without the rows of the title: a row with a pixel of fg, and the two rows on each side of it, where the edges of the title
	// blend fg into the fill and may pass for fg2.
	entry, ok := findExposed(panel.Children, "core.notices.entry", "")
	if !ok {
		t.Fatal("the notice center has no entry")
	}
	end := box(at).Bounds.X
	// The frame is read once: pixelOf reads the image and the element tree at each call.
	frame := f.tester.Image()
	scale := float32(frame.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	pixel := func(x, y float32) color.RGBA { return frame.RGBAAt(int(x*scale), int(y*scale)) }
	titleRow := func(y float32) bool {
		for x := chip.X; x < end; x++ {
			if sameAs(pixel(x, y), palette.Fg) {
				return true
			}
		}
		return false
	}
	var title []float32
	for y := entry.Bounds.Y; y < chip.Y; y++ {
		if titleRow(y) {
			title = append(title, y)
		}
	}
	nearTitle := func(y float32) bool {
		for _, row := range title {
			if y >= row-2 && y <= row+2 {
				return true
			}
		}
		return false
	}
	fg2 := 0
	for y := entry.Bounds.Y; y < chip.Y; y++ {
		if nearTitle(y) {
			continue
		}
		for x := chip.X; x < end; x++ {
			if sameAs(pixel(x, y), palette.Fg2) {
				fg2++
			}
		}
	}
	if fg2 == 0 {
		t.Errorf("the text of the entry draws no pixel of fg2 %v between its title and its source chip", palette.Fg2)
	}
}
