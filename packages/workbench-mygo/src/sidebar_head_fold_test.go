package workbench

import (
	"strings"
	"testing"
)

// The hide button of a window sidebar head is the design × (docs/design/settings-projects-plugins.html, the ghost button with the close icon), the card-close
// icon of the declaration on the 16 box of the design icons at the named stroke icon, on every side. A chevron is not the hide button of the head.
func TestTheHeadHideGlyphIsTheDesignCloseOnItsSixteenViewBox(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	m, err := readSidebarMetrics(declared)
	if err != nil {
		t.Fatal(err)
	}
	if want := iconDocument(declared, "card-close", "icon", declared.Icons["card-close"].SVG); m.HideIcon != want {
		t.Errorf("the hide glyph is %q, not the declared card-close %q", m.HideIcon, want)
	}
	if !strings.Contains(m.HideIcon, `<path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/>`) {
		t.Errorf("the hide glyph %q is not the design close", m.HideIcon)
	}
	w, h := foldIcon(m.HideIcon).Size()
	if w != 16 || h != 16 {
		t.Errorf("the hide glyph is %v by %v, not the design icon size 16 by 16", w, h)
	}
}
