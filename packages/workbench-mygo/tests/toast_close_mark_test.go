package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// closeMarkPixels counts the pixels of node that have the colour token, within the tolerance of closeTo.
func closeMarkPixels(f *tabShell, node ui.ElementNode, token color.RGBA) int {
	count := 0
	for y := node.Bounds.Y; y < node.Bounds.Y+node.Bounds.H; y++ {
		for x := node.Bounds.X; x < node.Bounds.X+node.Bounds.W; x++ {
			if closeTo(f.pixelOf(x, y), token, 2) {
				count++
			}
		}
	}
	return count
}

// TestTheToastCloseMarkDrawsFg2AtRestAndFgWhenHovered: the close mark of a toast that stays is the design's ghost close button, whose
// icon is drawn in fg2 at rest and in fg while the pointer is on the button (docs/design/settings-projects-plugins.html, .c-btn.ghost on line 180 and
// .c-btn.ghost:hover on line 181).
func TestTheToastCloseMarkDrawsFg2AtRestAndFgWhenHovered(t *testing.T) {
	f := noticeShell(t, nil, "first failed")
	f.run(t, "core.settings.theme", `{"name":"midnight","mode":"dark"}`)
	f.settle()
	fg, fg2 := themeToken(t, "midnight", "dark", "fg"), themeToken(t, "midnight", "dark", "fg2")
	close := element(t, f.tester, "core.notices.close", f.noticeFor("first failed"))
	if closeMarkPixels(f, close, fg2) == 0 {
		t.Fatalf("the close mark draws no fg2 %v pixel at rest", fg2)
	}
	if n := closeMarkPixels(f, close, fg); n > 0 {
		t.Fatalf("the close mark draws %d fg %v pixels at rest, want fg2 only", n, fg)
	}
	f.tester.Move(close.Bounds.X+close.Bounds.W/2, close.Bounds.Y+close.Bounds.H/2)
	f.settle()
	close = element(t, f.tester, "core.notices.close", f.noticeFor("first failed"))
	if closeMarkPixels(f, close, fg) == 0 {
		t.Fatalf("the hovered close mark draws no fg %v pixel", fg)
	}
}
