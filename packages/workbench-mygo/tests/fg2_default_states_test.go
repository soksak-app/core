package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"
)

// tokenScale is the scale of the frame in which tokenPixels finds the pixels of a text color. A glyph drawn in a token has pixels of
// exactly that color only where a stroke covers a device pixel fully. At scale 1 the strokes of 12-point text cover no device pixel
// fully in the fonts that Pango draws them with on Linux: the brightest pixel of the label of the off segment choice holds 88 % of the way from the background
// to fg2, and that of the + of the step button 98 %. At scale 2 a stroke as wide as one point is two device pixels wide and covers at
// least one device pixel fully wherever it falls; on Linux every text that the token tests read then has pixels of its token.
const tokenScale = 2

// tokenPixels counts the device pixels of box, in DIPs, that match token within 2 per channel. A glyph drawn in the token has fully
// covered pixels of that color; a glyph drawn in a darker token such as muted has none, because its pixels blend it with the background
// and never pass it. The caller draws the frame at tokenScale.
func tokenPixels(f *shellFixture, box ui.Rect, token color.RGBA) int {
	f.t.Helper()
	image := f.tester.Image()
	scale := float32(image.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	if scale != tokenScale {
		f.t.Fatalf("the frame is drawn at scale %v, tokenPixels reads a frame at scale %v", scale, tokenScale)
	}
	count := 0
	for y := int(box.Y * scale); y < int((box.Y+box.H)*scale); y++ {
		for x := int(box.X * scale); x < int((box.X+box.W)*scale); x++ {
			if closeTo(image.RGBAAt(x, y), token, 2) {
				count++
			}
		}
	}
	return count
}

// fg2Glyphs draws the frame at tokenScale and counts the pixels of the box of a label that match the token fg2 (tokenPixels).
func fg2Glyphs(t *testing.T, f *shellFixture, label string) (int, bool) {
	if _, ok := f.tester.Find(label); !ok {
		return 0, false
	}
	f.tester.SetScale(tokenScale)
	box := revealText(f, label)
	return tokenPixels(f, box, themeToken(t, "midnight", "dark", "fg2")), true
}

// The default states of the settings controls draw the token fg2, as the design draws them (docs/design/settings-projects-plugins.html: .c-nav-i, .c-seg-b,
// .c-step, .c-btn.ghost and .c-theme-n default to fg2). Each case reads one default state; none draws the token muted.
func TestTheDefaultStatesOfTheSettingsControlsDrawFg2(t *testing.T) {
	type stateCase struct {
		name  string
		setup func(f *shellFixture)
		label string
	}
	installed := func(f *shellFixture) {
		f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	}
	appearance := func(f *shellFixture) {
		f.runQuiet("core.settings-tab.nav", map[string]any{"page": "appearance"})
	}
	behavior := func(f *shellFixture) {
		f.runQuiet("core.settings-tab.nav", map[string]any{"page": "behavior"})
	}
	cases := []stateCase{
		{"nav item off", installed, "모양"},
		{"segment choice off", behavior, "카드마다 하나"},
		{"step button", appearance, "+"},
		{"theme name off", appearance, "nord"},
		{"ghost button", func(f *shellFixture) {
			installed(f)
			f.clickQuiet("core.settings-tab.plugin", "plugin:card")
			f.clickQuiet("core.settings-tab.delete", "")
		}, "취소"},
	}
	for _, kase := range cases {
		t.Run(kase.name, func(t *testing.T) {
			f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
			f.clickQuiet("core.chrome.settings", "")
			f.runQuiet("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
			kase.setup(f)
			// The fixture asks for a choice of its terminal plugin with an error toast, which lies above the status bar at the bottom
			// right over the step button; the case closes the shown toasts so it reads the control alone.
			for _, toast := range f.toasts() {
				f.runQuiet("core.notices.close", map[string]any{"id": toast.ID})
			}
			count, ok := fg2Glyphs(t, f, kase.label)
			if !ok {
				t.Fatalf("the label %s is not drawn; texts %q", kase.label, f.tester.Texts())
			}
			if count == 0 {
				t.Errorf("the default %s has no pixel of the token fg2 in its label", kase.name)
			}
		})
	}
}

// The design gives the name of a theme swatch no hover color (.c-theme-n), so a hovered swatch that is not chosen keeps its name in fg2,
// as the page keeps it.
func TestTheHoveredThemeNameKeepsFg2(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "appearance"})
	box, ok := f.tester.Find("nord")
	if !ok {
		t.Fatalf("the swatch nord is not drawn; texts %q", f.tester.Texts())
	}
	f.tester.Move(box.X+box.W/2, box.Y+box.H/2)
	f.tester.Frame()
	if count, _ := fg2Glyphs(t, f, "nord"); count == 0 {
		t.Fatal("the hovered name nord has no pixel of the token fg2")
	}
}
