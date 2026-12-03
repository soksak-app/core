package workbench_test

import "testing"

// TestTheCenterCloseGlyphIsFg2AtRestAndFgWhenHovered: the close glyph of the open notice center is the design's ghost close button, whose
// icon is drawn in fg2 at rest and in fg while the pointer is on the button (docs/design/settings-projects-plugins.html, .c-btn.ghost on line 180 and
// .c-btn.ghost:hover on line 181).
func TestTheCenterCloseGlyphIsFg2AtRestAndFgWhenHovered(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	// At scale 1 the 1.3 point stroke of the glyph never covers a device pixel fully, so the colour is sampled at scale 2.
	f.tester.SetScale(2)
	f.run(t, "core.settings.theme", `{"name":"midnight","mode":"dark"}`)
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	fg, fg2 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg2")
	close := element(t, f.tester, "core.notices.toggle", "")
	if closeMarkPixels(f, close, fg2) == 0 {
		t.Fatalf("the center close glyph draws no fg2 %v pixel at rest", fg2)
	}
	if n := closeMarkPixels(f, close, fg); n > 0 {
		t.Fatalf("the center close glyph draws %d fg %v pixels at rest, want fg2 only", n, fg)
	}
	f.tester.Move(close.Bounds.X+close.Bounds.W/2, close.Bounds.Y+close.Bounds.H/2)
	f.settle()
	close = element(t, f.tester, "core.notices.toggle", "")
	if closeMarkPixels(f, close, fg) == 0 {
		t.Fatalf("the hovered center close glyph draws no fg %v pixel", fg)
	}
}
