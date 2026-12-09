package workbench_test

import (
	"image/color"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The filters of the open notice center draw the look of the page rule .notice-center__filters button (packages/workbench/app.css): no
// fill and no ring on the card of the center, notice-seg-h high, the label at the caption size after notice-filter-pad, in muted, and the
// chosen filter in fg at weight 600. No design file draws the notice filters, so the page is the reference (F2011-2). The filter
// element holds its label, so its node gives the size and the weight of the label.
func TestTheNoticeFiltersDrawTheLookOfThePage(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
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
	pad, ok := declared.Box("notice-filter-pad")
	if !ok {
		t.Fatal("the chrome box notice-filter-pad is not declared")
	}
	size := float32(status[map[string]any](t, f.shellFixture, "core.settings")["values"].(map[string]any)["size"].(float64))
	caption := size * metric("text-caption-at-base") / metric("text-base")
	height := metric("notice-seg-h")
	palette := f.palette()
	tree := f.tester.ElementTree()
	// The frame is read once: pixelOf reads the image and the element tree at each call.
	frame := f.tester.Image()
	scale := float32(frame.Bounds().Dx()) / tree[0].Bounds.W
	for _, c := range []struct {
		filter string
		chosen bool
	}{{"all", true}, {"problems", false}, {"progress", false}} {
		node, ok := keyed(tree, "core.notices.filter", ":"+c.filter)
		if !ok {
			t.Fatalf("the notice center has no filter %s", c.filter)
		}
		b := node.Bounds
		if b.H < height-0.5 || b.H > height+0.5 {
			t.Errorf("the filter %s is %v points high, the page draws it notice-seg-h %v high", c.filter, b.H, height)
		}
		if node.FontSize < caption-0.01 || node.FontSize > caption+0.01 {
			t.Errorf("the label of the filter %s is %v points, the page draws the caption size %v", c.filter, node.FontSize, caption)
		}
		if weight := node.FontWeight; c.chosen != (weight == 600) {
			t.Errorf("the filter %s has weight %d; the page draws the chosen filter at 600 and the others at the regular weight", c.filter, weight)
		}
		// The edge of the filter and its padding before the label show the card of the center: no ring, no fill.
		mid := int((b.Y + b.H/2) * scale)
		for _, x := range []float32{b.X + 0.5, b.X + 3} {
			if p := frame.RGBAAt(int(x*scale), mid); !sameAs(p, palette.Card) {
				t.Errorf("the filter %s draws %v at x %v, the page draws no fill and no ring on the card %v", c.filter, p, x, palette.Card)
			}
		}
		// The label starts after notice-filter-pad: the first column of the filter with a pixel that is not the card. The left side
		// bearing of the first glyph adds up to two points.
		first := float32(-1)
		for x := b.X; x < b.X+b.W && first < 0; x += 1 / scale {
			for y := b.Y; y < b.Y+b.H; y += 1 / scale {
				if !sameAs(frame.RGBAAt(int(x*scale), int(y*scale)), palette.Card) {
					first = x - b.X
					break
				}
			}
		}
		if left := float32(pad[3]); first < left-0.5 || first > left+2.5 {
			t.Errorf("the label of the filter %s starts %v points into it, the page pads it by notice-filter-pad %v", c.filter, first, left)
		}
		// A solid text reaches its own color at its brightest pixel, and the anti-aliased edges of the glyphs are darker on the dark
		// theme; the edges of an fg2 label pass for muted, so the brightest pixel tells the color of the label.
		ink := palette.Muted
		if c.chosen {
			ink = palette.Fg
		}
		var best color.RGBA
		for y := b.Y; y < b.Y+b.H; y += 1 / scale {
			for x := b.X; x < b.X+b.W; x += 1 / scale {
				p := frame.RGBAAt(int(x*scale), int(y*scale))
				if int(p.R)+int(p.G)+int(p.B) > int(best.R)+int(best.G)+int(best.B) {
					best = p
				}
			}
		}
		if !sameAs(best, ink) {
			t.Errorf("the label of the filter %s draws %v at its brightest, the page draws it in %v", c.filter, best, ink)
		}
	}
}
