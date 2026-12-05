package workbench

import "testing"

// The hide button of a window sidebar head is the design × (docs/design/settings-projects-plugins.html, the ghost button with the close icon), the card-close
// glyph of the declaration on the 16 viewBox of the design icons, on every side. A chevron is not the hide button of the head.
func TestTheHeadHideGlyphIsTheDesignCloseOnItsSixteenViewBox(t *testing.T) {
	const close = "M4.5 4.5l7 7M11.5 4.5l-7 7"
	for _, side := range []string{"left", "right", "top", "bottom"} {
		if got := foldPaths[side]; got != close {
			t.Errorf("the hide glyph of the %s head is %q, not the design close %q", side, got, close)
		}
	}
	w, h := foldIcon(close, 1.6).Size()
	if w != 16 || h != 16 {
		t.Errorf("the hide glyph is %v by %v, not the design icon size 16 by 16", w, h)
	}
}
