package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The key hint line of the project home draws each key as its own chip, followed by its label, in the order of the design's
// footer (docs/design/settings-projects-plugins.html, .ln-foot: kbd, then the label, with a gap of 14 points between the pairs).
// The keys of core.home.confirm and core.settings.open are in the key text of the platform (docs/spec/projects.md#project-home).
func TestTheHomeKeyHintDrawsEachKeyAsAChipBeforeItsLabel(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.run("core.projects.browse", nil)
	f.settle()
	pairs := [][2]string{{"↑↓", "이동"}, {"Enter", "열기"}, {platformKey("⌘⌫", "Ctrl+Backspace"), "목록에서 빼기"}, {platformKey("⌘,", "Ctrl+,"), "설정 · 플러그인"}}
	previous := float32(-1)
	for _, pair := range pairs {
		key, ok := f.tester.Find(pair[0])
		if !ok {
			t.Fatalf("the key %q of the hint is not drawn as its own chip; texts %q", pair[0], f.tester.Texts())
		}
		label, ok := f.tester.Find(pair[1])
		if !ok {
			t.Fatalf("the label %q of the hint is not drawn; texts %q", pair[1], f.tester.Texts())
		}
		if centre(key) != centre(label) || key.X >= label.X {
			t.Fatalf("the key %q at %+v is not on the line of its label %q at %+v, before it", pair[0], key, pair[1], label)
		}
		if key.X <= previous {
			t.Fatalf("the key %q is not after the label of the previous pair", pair[0])
		}
		previous = label.X
	}
}

// centre is the vertical middle of a drawn node, so that a chip and its label share one line.
func centre(node ui.Rect) float32 { return node.Y + node.H/2 }

// The text of a key chip of the project home is the token fg2 of the theme, as the design's footer kbd is (docs/design/settings-projects-plugins.html,
// `.ln-foot kbd` with color var(--fg2)), and no pixel of the chip is the token fg.
func TestTheHomeKeyChipTextIsTheFg2Token(t *testing.T) {
	f := newShell(t, &storedHost{})
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.projects.browse", nil)
	f.settle()
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	fg := themeToken(t, "midnight", "dark", "fg")
	key, ok := f.tester.Find("↑↓")
	if !ok {
		t.Fatal("the key ↑↓ of the hint is not drawn")
	}
	drawnFg2, drawnFg := false, false
	for y := key.Y; y < key.Y+key.H; y++ {
		for x := key.X; x < key.X+key.W; x++ {
			pixel := f.pixelOf(x, y)
			drawnFg2 = drawnFg2 || closeTo(pixel, fg2, 24)
			drawnFg = drawnFg || closeTo(pixel, fg, 24)
		}
	}
	if !drawnFg2 || drawnFg {
		t.Fatalf("the key chip draws fg2 %v: %v, fg %v: %v; want fg2 only", fg2, drawnFg2, fg, drawnFg)
	}
}
