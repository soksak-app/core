package workbench_test

import (
	"image/color"
	"math"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// statusBarText is the lowest node of the window with the label, which is the status bar copy of the text.
func statusBarText(f *shellFixture, label string) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if node.Label == label && (!ok || node.Bounds.Y > found.Bounds.Y) {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// TestTheStatusBarProjectNameIsTheFg3Token: the project name of the workspace status bar is a plain text of the bar, which the design
// draws in the token fg3 (docs/design/settings-projects-plugins.html, .sbar).
func TestTheStatusBarProjectNameIsTheFg3Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	text, ok := statusBarText(f, "alpha")
	if !ok {
		t.Fatalf("the project name is not drawn; texts %q", f.tester.Texts())
	}
	fg3 := themeToken(t, "midnight", "dark", "fg3")
	fg := themeToken(t, "midnight", "dark", "fg")
	drawnFg3, drawnFg := 0, 0
	for y := text.Bounds.Y; y < text.Bounds.Y+text.Bounds.H; y++ {
		for x := text.Bounds.X; x < text.Bounds.X+text.Bounds.W; x++ {
			pixel := f.pixelOf(x, y)
			if closeTo(pixel, fg3, 2) {
				drawnFg3++
			}
			if closeTo(pixel, fg, 2) {
				drawnFg++
			}
		}
	}
	if drawnFg3 == 0 || drawnFg > 0 {
		t.Fatalf("the project name draws fg3 %v: %d pixels, fg %v: %d pixels; want fg3 only", fg3, drawnFg3, fg, drawnFg)
	}
}

// TestTheStatusBarBackLinkIsTheFg2Token: the back link of the home status bar is a button of the bar, which the design draws in the token
// fg2 (docs/design/settings-projects-plugins.html, .sbar button).
func TestTheStatusBarBackLinkIsTheFg2Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.home.show", nil)
	f.settle()
	text, ok := f.tester.Find("← 작업 화면으로")
	if !ok {
		t.Fatalf("the back link is not drawn; texts %q", f.tester.Texts())
	}
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	fg := themeToken(t, "midnight", "dark", "fg")
	drawnFg2, drawnFg := 0, 0
	for y := text.Y; y < text.Y+text.H; y++ {
		for x := text.X; x < text.X+text.W; x++ {
			pixel := f.pixelOf(x, y)
			if closeTo(pixel, fg2, 2) {
				drawnFg2++
			}
			if closeTo(pixel, fg, 2) {
				drawnFg++
			}
		}
	}
	if drawnFg2 == 0 || drawnFg > 0 {
		t.Fatalf("the back link draws fg2 %v: %d pixels, fg %v: %d pixels; want fg2 only", fg2, drawnFg2, fg, drawnFg)
	}
}

// statusBarTextPrefix is the lowest node of the window whose label starts with the prefix, which is the status bar copy of a text.
func statusBarTextPrefix(f *shellFixture, prefix string) (ui.ElementNode, bool) {
	var found ui.ElementNode
	ok := false
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if strings.HasPrefix(node.Label, prefix) && (!ok || node.Bounds.Y > found.Bounds.Y) {
				found, ok = node, true
			}
			walk(node.Children)
		}
	}
	walk(f.tester.ElementTree())
	return found, ok
}

// TestTheStatusBarCardCountAndThemeAreTheFg3Token: the card count and the theme text of the workspace status bar are plain texts of the
// bar, which the design draws in the token fg3 (docs/design/settings-projects-plugins.html, .sbar).
func TestTheStatusBarCardCountAndThemeAreTheFg3Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg3 := themeToken(t, "midnight", "dark", "fg3")
	for _, prefix := range []string{"카드 ", "midnight"} {
		text, ok := statusBarTextPrefix(f, prefix)
		if !ok {
			t.Fatalf("the status text %q is not drawn; texts %q", prefix, f.tester.Texts())
		}
		drawnFg3 := 0
		for y := text.Bounds.Y; y < text.Bounds.Y+text.Bounds.H; y++ {
			for x := text.Bounds.X; x < text.Bounds.X+text.Bounds.W; x++ {
				pixel := f.pixelOf(x, y)
				if closeTo(pixel, fg3, 2) {
					drawnFg3++
				}
			}
		}
		if drawnFg3 == 0 {
			t.Fatalf("no pixel of the status text %q draws fg3 %v", prefix, fg3)
		}
	}
}

// TestTheStatusBarBackgroundIsTheBg2Token: the workspace status bar fills its row with the token bg2, which the design draws as the
// background of .sbar (docs/design/settings-projects-plugins.html).
func TestTheStatusBarBackgroundIsTheBg2Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	bar, ok := statusBarText(f, "core.statusbar")
	if !ok {
		t.Fatalf("the status bar is not drawn; texts %q", f.tester.Texts())
	}
	bg2 := themeToken(t, "midnight", "dark", "bg2")
	card := themeToken(t, "midnight", "dark", "card")
	x, y := bar.Bounds.X+2, bar.Bounds.Y+bar.Bounds.H/2
	if got := f.pixelOf(x, y); got != bg2 {
		t.Fatalf("the status bar background at (%v, %v) is %v; want bg2 %v (card %v)", x, y, got, bg2, card)
	}
}

// TestTheStatusBarTopBorderIsTheLineToken: the top border of the workspace status bar is the token line, which the design draws as the
// border-top of .sbar (docs/design/settings-projects-plugins.html).
func TestTheStatusBarTopBorderIsTheLineToken(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	bar, ok := statusBarText(f, "core.statusbar")
	if !ok {
		t.Fatalf("the status bar is not drawn; texts %q", f.tester.Texts())
	}
	line := themeToken(t, "midnight", "dark", "line")
	edge := themeToken(t, "midnight", "dark", "edge")
	x, y := bar.Bounds.X+bar.Bounds.W/2, bar.Bounds.Y
	if got := f.pixelOf(x, y); got != line {
		t.Fatalf("the status bar top border at (%v, %v) is %v; want line %v (edge %v)", x, y, got, line, edge)
	}
}

// TestTheStatusBarTextDoesNotFollowTheSizeSetting: the text of the workspace status bar is the declared status font of 11px in the mono
// font, which does not change with the control text size setting (docs/spec/external-sidebars.md#status-bar).
func TestTheStatusBarTextDoesNotFollowTheSizeSetting(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	before, ok := statusBarText(f, "alpha")
	if !ok {
		t.Fatalf("the project name is not drawn; texts %q", f.tester.Texts())
	}
	f.run("core.settings.change", map[string]any{"key": "size", "value": 18.0, "scope": "common"})
	f.settle()
	after, ok := statusBarText(f, "alpha")
	if !ok {
		t.Fatalf("the project name is not drawn after the size change; texts %q", f.tester.Texts())
	}
	if after.Bounds.W != before.Bounds.W || after.Bounds.H != before.Bounds.H {
		t.Fatalf("the status text is %v x %v at the size 13 and %v x %v at the size 18; want the same declared font", before.Bounds.W, before.Bounds.H, after.Bounds.W, after.Bounds.H)
	}
}

// TestTheStatusBarButtonsAreTheFg2Token: the buttons Home of the workspace status bar and + New window of the home status line are buttons of
// the bar, which the design draws in the token fg2 (docs/design/settings-projects-plugins.html, .sbar button).
func TestTheStatusBarButtonsAreTheFg2Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	home, ok := statusBarText(f, "홈")
	if !ok {
		t.Fatalf("the home button of the status bar is not drawn; texts %q", f.tester.Texts())
	}
	drawnFg2 := 0
	for y := home.Bounds.Y; y < home.Bounds.Y+home.Bounds.H; y++ {
		for x := home.Bounds.X; x < home.Bounds.X+home.Bounds.W; x++ {
			if closeTo(f.pixelOf(x, y), fg2, 2) {
				drawnFg2++
			}
		}
	}
	if drawnFg2 == 0 {
		t.Fatalf("the home button of the status bar draws no fg2 %v pixel", fg2)
	}
	f.run("core.home.show", nil)
	f.settle()
	newWindow, ok := f.tester.Find("+ 새 창")
	if !ok {
		t.Fatalf("the new window button of the home status line is not drawn; texts %q", f.tester.Texts())
	}
	drawnFg2 = 0
	for y := newWindow.Y; y < newWindow.Y+newWindow.H; y++ {
		for x := newWindow.X; x < newWindow.X+newWindow.W; x++ {
			if closeTo(f.pixelOf(x, y), fg2, 2) {
				drawnFg2++
			}
		}
	}
	if drawnFg2 == 0 {
		t.Fatalf("the new window button of the home status line draws no fg2 %v pixel", fg2)
	}
}

// TestTheStatusBarButtonDrawsTheFgTokenOnHover: the pointer over the button Home of the workspace status bar draws its label in the token fg,
// as the design's hover of a status bar button does (docs/design/settings-projects-plugins.html, .sbar button:hover).
func TestTheStatusBarButtonDrawsTheFgTokenOnHover(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	home, ok := statusBarText(f, "홈")
	if !ok {
		t.Fatalf("the home button of the status bar is not drawn; texts %q", f.tester.Texts())
	}
	f.tester.Move(home.Bounds.X+home.Bounds.W/2, home.Bounds.Y+home.Bounds.H/2)
	f.settle()
	home, _ = statusBarText(f, "홈")
	fg := themeToken(t, "midnight", "dark", "fg")
	drawnFg := 0
	for y := home.Bounds.Y; y < home.Bounds.Y+home.Bounds.H; y++ {
		for x := home.Bounds.X; x < home.Bounds.X+home.Bounds.W; x++ {
			if closeTo(f.pixelOf(x, y), fg, 2) {
				drawnFg++
			}
		}
	}
	if drawnFg == 0 {
		t.Fatalf("the home button draws no fg %v pixel while the pointer is on it", fg)
	}
}

// fgPixelsInWidestRow counts the pixels of the colour fg in the row of the element that holds the most of them: an underline fills a row
// across the label, which no row of the glyphs does.
func fgPixelsInWidestRow(f *shellFixture, node ui.ElementNode, fg color.RGBA) int {
	most := 0
	for y := node.Bounds.Y; y < node.Bounds.Y+node.Bounds.H; y++ {
		count := 0
		for x := node.Bounds.X; x < node.Bounds.X+node.Bounds.W; x++ {
			if closeTo(f.pixelOf(x, y), fg, 2) {
				count++
			}
		}
		most = max(most, count)
	}
	return most
}

// TestTheHoveredStatusBarButtonIsUnderlined: the label of the hovered button Home of the workspace status bar has an underline, which the
// design draws for .sbar button:hover (docs/design/settings-projects-plugins.html). The underline fills one row across the label.
func TestTheHoveredStatusBarButtonIsUnderlined(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg := themeToken(t, "midnight", "dark", "fg")
	home, ok := statusBarText(f, "홈")
	if !ok {
		t.Fatalf("the home button of the status bar is not drawn; texts %q", f.tester.Texts())
	}
	resting := fgPixelsInWidestRow(f, home, fg)
	f.tester.Move(home.Bounds.X+home.Bounds.W/2, home.Bounds.Y+home.Bounds.H/2)
	f.settle()
	home, _ = statusBarText(f, "홈")
	hovered := fgPixelsInWidestRow(f, home, fg)
	t.Logf("fg pixels in the widest row: resting %d, hovered %d", resting, hovered)
	if float32(hovered) < home.Bounds.W*0.8 || hovered <= resting {
		t.Fatalf("the hovered home button has no underline: %d fg pixels in its widest row of %v, resting %d", hovered, home.Bounds.W, resting)
	}
}

// TestAStatusBarTextIsOneLineOfTheLineHeight: a text of the status bar is one line of the line height line-height at statusbar-text,
// in whole points as the page lays out the line of a .statusbar item, not the natural height of its font.
func TestAStatusBarTextIsOneLineOfTheLineHeight(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	want := float32(math.Floor(declared.ChromeNumber("statusbar-text", "px") * declared.ChromeNumber("line-height", "")))
	home, ok := statusBarText(f, "홈")
	if !ok {
		t.Fatalf("the home button of the status bar is not drawn; texts %q", f.tester.Texts())
	}
	if home.Bounds.H != want {
		t.Fatalf("the home text of the status bar is %v high, want the line %v", home.Bounds.H, want)
	}
}

// TestTheStatusBarStaysAtTheBottomEdgeBehindTheSettingsTab: the main window keeps its status bar at its bottom edge while the settings tab
// is in front (docs/spec/external-sidebars.md#status-bar), so the tab, which draws in the content rectangle, does not move it under the
// chrome.
func TestTheStatusBarStaysAtTheBottomEdgeBehindTheSettingsTab(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.open", nil)
	f.settle()
	home, ok := statusBarText(f, "홈")
	if !ok {
		t.Fatalf("the home button of the status bar is not drawn; texts %q", f.tester.Texts())
	}
	if top := fixtureHeight - statusBarHeight(t); home.Bounds.Y < top {
		t.Fatalf("the status bar text 홈 stands at y %v while the settings tab is in front, above the bottom bar at %v", home.Bounds.Y, top)
	}
}
