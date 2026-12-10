package workbench_test

import (
	"image"
	"image/color"
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// noticeFrame is the frame of the fixture read once, since pixelOf reads the image and the element tree at each call.
type noticeFrame struct {
	image *image.RGBA
	scale float32
}

func readNoticeFrame(f *shellFixture) noticeFrame {
	img := f.tester.Image()
	return noticeFrame{img, float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W}
}

func (n noticeFrame) at(x, y float32) color.RGBA {
	return n.image.RGBAAt(int(x*n.scale), int(y*n.scale))
}

// brightestIn is the pixel of the box with the largest sum of channels: a solid text reaches its own color there, and the anti-aliased
// edges of the glyphs are darker on the dark theme.
func (n noticeFrame) brightestIn(b ui.Rect) color.RGBA {
	var best color.RGBA
	for y := b.Y; y < b.Y+b.H; y += 1 / n.scale {
		for x := b.X; x < b.X+b.W; x += 1 / n.scale {
			p := n.at(x, y)
			if int(p.R)+int(p.G)+int(p.B) > int(best.R)+int(best.G)+int(best.B) {
				best = p
			}
		}
	}
	return best
}

// inkOver reports whether a pixel is the ink drawn over the base at a coverage of at least least: the coverage is read from the channel
// where the ink and the base differ most, and every channel must then match the mix within two steps.
func inkOver(p color.RGBA, ink, base ui.Color, least float64) bool {
	type pair struct{ got, ink, base uint8 }
	channels := []pair{{p.R, ink.R, base.R}, {p.G, ink.G, base.G}, {p.B, ink.B, base.B}}
	widest := channels[0]
	for _, each := range channels[1:] {
		if math.Abs(float64(each.ink)-float64(each.base)) > math.Abs(float64(widest.ink)-float64(widest.base)) {
			widest = each
		}
	}
	if widest.ink == widest.base {
		return sameAs(p, ink)
	}
	cover := (float64(widest.got) - float64(widest.base)) / (float64(widest.ink) - float64(widest.base))
	if cover < least || cover > 1.01 {
		return false
	}
	return sameAs(p, tinted(base, ui.Color{R: ink.R, G: ink.G, B: ink.B, A: uint8(math.Round(math.Min(cover, 1) * 255))}))
}

// The open notice center draws the lines and the text buttons of the page (packages/workbench/app.css, F2011-4): the panel inside its
// border of bw in line2 (.notice-center), the filter row above a line of bw in rule (.notice-center__filters), each entry and the foot
// below one (.notice-center__entry, .notice-center__foot), the clear button of a group as a text in fg3 at the caption size and weight
// 650 of its label (.notice-center__label button), and the clear-all button of the foot as a text in rail at the caption size and the
// regular weight (.notice-center__foot button), neither with a frame or a fill.
func TestTheNoticeCenterDrawsTheLinesAndTextButtonsOfThePage(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown"}); err != nil {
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
	size := float32(status[map[string]any](t, f.shellFixture, "core.settings")["values"].(map[string]any)["size"].(float64))
	caption := size * metric("text-caption-at-base") / metric("text-base")
	palette := f.palette()
	tree := f.tester.ElementTree()
	frame := readNoticeFrame(f.shellFixture)
	node := func(name, item string) ui.ElementNode {
		t.Helper()
		found, ok := keyed(tree, name, item)
		if !ok {
			t.Fatalf("the notice center has no element %s %q", name, item)
		}
		return found
	}

	panel := node("core.notices.panel", "").Bounds
	if p := frame.at(panel.X+0.25, panel.Y+panel.H/2); !sameAs(p, palette.Line2) {
		t.Errorf("the panel draws %v at its left edge, the page draws its border in line2 %v", p, palette.Line2)
	}
	var filters ui.ElementNode
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, n := range nodes {
			if n.Role == ui.RoleRadioGroup {
				filters = n
			}
			walk(n.Children)
		}
	}
	walk(tree)
	if filters.Role != ui.RoleRadioGroup {
		t.Fatal("the notice center has no filter row")
	}
	// The filter row pads its filters by notice-bar-pad-bottom and draws its rule under that padding (noticeFilters of
	// docs/spec/components/notice.json), so the rule lies notice-bar-pad-bottom under the filters.
	row := filters.Bounds
	under := row.Y + row.H + metric("notice-bar-pad-bottom") + 0.25
	if p := frame.at(row.X+row.W/2, under); !sameAs(p, palette.Rule) {
		t.Errorf("the filter row draws %v notice-bar-pad-bottom under its filters, the page draws a line in rule %v there", p, palette.Rule)
	}
	// An entry is keyed by its id, as the center draws it on every host.
	entry := node("core.notices.entry", entryTitled(t, f.shellFixture, "Shown").ID).Bounds
	if p := frame.at(entry.X+entry.W/2, entry.Y+0.25); !sameAs(p, palette.Rule) {
		t.Errorf("the entry draws %v at its top, the page draws a line in rule %v above it", p, palette.Rule)
	}
	all := node("core.notices.clear-all", "").Bounds
	// The line above the foot lies within notice-foot-pad-y, the padding of noticeFoot, and the line itself above the clear-all button.
	pad, ok := declared.Metric("notice-foot-pad-y")
	if !ok {
		t.Fatal("the chrome metric notice-foot-pad-y is not declared")
	}
	found := false
	for y := all.Y - 1; y > all.Y-float32(pad)-all.H-2 && !found; y -= 1 / frame.scale {
		found = sameAs(frame.at(all.X+all.W/2, y), palette.Rule)
	}
	if !found {
		t.Errorf("the foot draws no line in rule %v above it, which the page draws", palette.Rule)
	}

	for _, c := range []struct {
		what, name, item string
		weight           int
		ink              ui.Color
	}{
		{"the clear button of the group", "core.notices.clear", "today", 650, palette.Fg3},
		{"the clear-all button of the foot", "core.notices.clear-all", "", 400, palette.Rail},
	} {
		n := node(c.name, c.item)
		b := n.Bounds
		if n.FontSize < caption-0.01 || n.FontSize > caption+0.01 {
			t.Errorf("%s is %v points, the page draws the caption size %v", c.what, n.FontSize, caption)
		}
		if n.FontWeight != c.weight {
			t.Errorf("%s has weight %d, the page draws %d", c.what, n.FontWeight, c.weight)
		}
		if p := frame.at(b.X+0.25, b.Y+b.H/2); !sameAs(p, palette.Card) {
			t.Errorf("%s draws %v at its edge, the page draws it without a frame or a fill on the card %v", c.what, p, palette.Card)
		}
		// A label at the regular weight covers no pixel of a caption glyph whole, so its brightest pixel is its ink over the card at
		// the coverage of that pixel: the ink of the label, not another color, at a coverage of at least nine tenths.
		if best := frame.brightestIn(b); !inkOver(best, c.ink, palette.Card, 0.9) {
			t.Errorf("%s draws %v at its brightest, the page draws it in %v over the card %v", c.what, best, c.ink, palette.Card)
		}
	}
}

// The action of an entry of the open center is the text button of the page (.toast__action): focus at the small size and weight 600,
// without a frame or a fill (F2011-4).
func TestTheNoticeActionInTheCenterIsTheTextButtonOfThePage(t *testing.T) {
	r := newViewRelay(t)
	surface := r.surface()
	r.call(surface, "runtime.command.register", map[string]any{"name": "textprobe.drop"})
	// The center opens before the notice, so no toast draws the same action.
	r.f.click("core.chrome.notices", "")
	r.f.settle()
	r.f.run("core.notices.add", map[string]any{"plugin": "textprobe", "kind": "warning", "title": "the drop waits",
		"action": map[string]any{"label": "버리기", "command": "textprobe.drop", "params": map[string]any{"what": "all"}}})
	r.f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	textBase, _ := declared.Metric("text-base")
	smallAt, _ := declared.Metric("text-small-at-base")
	size := status[map[string]any](t, r.f, "core.settings")["values"].(map[string]any)["size"].(float64)
	small := float32(size * smallAt / textBase)
	action, ok := keyed(r.f.tester.ElementTree(), "core.notices.action", entryTitled(t, r.f, "the drop waits").ID)
	if !ok {
		t.Fatalf("the center draws no action 버리기: %q", r.f.tester.Texts())
	}
	palette := r.f.palette()
	frame := readNoticeFrame(r.f)
	b := action.Bounds
	if action.FontSize < small-0.01 || action.FontSize > small+0.01 {
		t.Errorf("the action is %v points, the page draws the small size %v", action.FontSize, small)
	}
	if action.FontWeight != 600 {
		t.Errorf("the action has weight %d, the page draws 600", action.FontWeight)
	}
	if p := frame.at(b.X+0.25, b.Y+b.H/2); sameAs(p, palette.Edge) || sameAs(p, palette.Bg) {
		t.Errorf("the action draws %v at its edge, the page draws it without a frame or a fill", p)
	}
	if best := frame.brightestIn(b); !sameAs(best, palette.Focus) {
		t.Errorf("the action draws %v at its brightest, the page draws it in focus %v", best, palette.Focus)
	}
}
