package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// After the settings tab closes, the work screen shows the hint that the settings are closed, with the open-settings button, which runs core.settings.open.
// A window that never opened the tab shows no hint, and the hint hides when the tab opens again (docs/spec/settings.md#opening-and-closing).
func TestTheClosedSettingsHintShowsAfterCloseAndHidesOnReopen(t *testing.T) {
	f := projectWithPlugins(t)
	if f.tester.HasText("설정이 닫혀 있다") {
		t.Fatal("a window that never opened the settings tab shows the closed hint")
	}
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	if !f.tester.HasText("설정이 닫혀 있다") || !f.tester.HasText("설정 열기") {
		t.Fatalf("the work screen shows no closed hint after the tab closed: %q", f.tester.Texts())
	}
	f.click("core.settings-tab.reopen", "")
	f.settle()
	if f.tester.HasText("설정이 닫혀 있다") {
		t.Fatal("the closed hint stays after the settings tab opened again")
	}
}

// The hint stands above the status bar at the bottom right of the work screen, so its open button does not cover the status line
// (docs/spec/settings.md#opening-and-closing).
func TestTheClosedSettingsHintEndsAboveTheStatusBar(t *testing.T) {
	f := projectWithPlugins(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	open := exposedNodeOf(f, "core.settings-tab.reopen", "").Bounds
	// The home button of the status bar is the first element inside the bar, so its top is the top of the status line.
	bar := exposedNodeOf(f, "core.statusbar.home", "").Bounds
	if bottom := open.Y + open.H; bottom > bar.Y+0.5 {
		t.Fatalf("the open button of the closed hint ends at y %v, below the status line whose content starts at %v", bottom, bar.Y)
	}
}

// The text of the closed hint is the token fg2 of the theme, as the design's `.closed-hint` draws it (docs/design/settings-projects-plugins.html). Some pixel of
// its glyphs matches fg2 within 2 per channel, the rule of the other text color tests: anti-aliased edges blend with the background and
// are not judged.
func TestTheClosedHintTextIsTheFg2Token(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	text, ok := f.tester.Find("설정이 닫혀 있다")
	if !ok {
		t.Fatalf("the closed hint text is not drawn; texts %q", f.tester.Texts())
	}
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	drawnFg2 := 0
	for y := text.Y; y < text.Y+text.H; y++ {
		for x := text.X; x < text.X+text.W; x++ {
			pixel := f.pixelOf(x, y)
			if closeTo(pixel, fg2, 2) {
				drawnFg2++
			}
		}
	}
	if drawnFg2 == 0 {
		t.Fatalf("no pixel of the closed hint text draws fg2 %v", fg2)
	}
}

// The open button of the closed hint is the primary Button of the component set at the size sm, as the page draws it (button({variant:
// "primary", size:"sm", icon:"settings"})): button-sm-h high, with its label at set-text-sm (docs/spec/settings.md#controls).
func TestTheOpenButtonOfTheClosedHintIsTheSmallPrimaryButton(t *testing.T) {
	f := projectWithPlugins(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	open := exposedNodeOf(f, "core.settings-tab.reopen", "")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	high, _ := declared.Metric("button-sm-h")
	text, _ := declared.Metric("set-text-sm")
	if float64(open.Bounds.H) != high || float64(open.FontSize) != text {
		t.Fatalf("the open button is %v high with its label at %v, want button-sm-h %v and set-text-sm %v", open.Bounds.H, open.FontSize, high, text)
	}
}

// The hint is the box of the design's .closed-hint: its open button ends closed-hint-pad-end and the border inside the box, whose edge
// stands space-4 from the right of the window, its text is set-text-sm high in its line, and the border line2 of the box stands closed-hint-pad-start before
// the text (docs/spec/settings.md#opening-and-closing).
func TestTheClosedHintIsTheBoxOfTheDesign(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the declaration has no metric %s", name)
		}
		return float32(value)
	}
	// The fixture window draws at scale 1, so the width of its image is the width of the window.
	right := float32(f.tester.Image().Bounds().Dx())
	open := exposedNodeOf(f, "core.settings-tab.reopen", "").Bounds
	edge := f.palette().BorderWidth
	if want := right - metric("space-4") - edge - metric("closed-hint-pad-end"); math.Abs(float64(open.X+open.W-want)) > 0.5 {
		t.Errorf("the open button ends at %v, not at %v inside the padding and the border of the box space-4 from the window edge", open.X+open.W, want)
	}
	text, ok := f.tester.Find("설정이 닫혀 있다")
	if !ok {
		t.Fatalf("the closed hint text is not drawn; texts %q", f.tester.Texts())
	}
	if node, ok := nodeLabeled(f.tester.ElementTree(), "설정이 닫혀 있다"); !ok || math.Abs(float64(node.FontSize-metric("set-text-sm"))) > 0.01 {
		t.Errorf("the text of the hint is at %v, not set-text-sm %v", node.FontSize, metric("set-text-sm"))
	}
	// The pixel column of the border before the text, at the start of the box, draws line2.
	// The box starts at a fraction of a pixel, so the border is the pixel column that holds the most of it: the one at the middle of
	// the border before the box of the text node.
	node, _ := nodeLabeled(f.tester.ElementTree(), "설정이 닫혀 있다")
	border := float32(math.Floor(float64(node.Bounds.X - metric("closed-hint-pad-start") - edge/2)))
	if pixel, want := f.pixelOf(border, text.Y+text.H/2), themeToken(t, "midnight", "dark", "line2"); !closeTo(pixel, want, 2) {
		t.Errorf("the border of the box at x %v is %v, not line2 %v", border, pixel, want)
	}
}

// The text of the hint and the label of its open button are in the UI font. The open button draws its label in the UI font, as .set-btn declares font-family ui-font: its width is its two borders, its
// two paddings set-btn-sm-pad, the icon set-menu-icon, the gap set-btn-gap and the label in ui-font at set-text-sm. The hint stands
// outside the settings tab, whose root sets that font, so a button that took the font of its place drew the label in another font
// (docs/spec/settings.md#controls).
func TestTheClosedHintDrawsItsTextAndButtonInTheUIFont(t *testing.T) {
	f := projectWithPlugins(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	open := exposedNodeOf(f, "core.settings-tab.reopen", "")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("the declaration has no metric %s", name)
		}
		return float32(value)
	}
	var label float32
	ui.NewTester(func(c *ui.Context) {
		label, _ = c.MeasureText(0, ui.Span{Text: "설정 열기", Font: declared.ChromeValue("ui-font"), Size: metric("set-text-sm"),
			Weight: int(declared.ChromeNumber("set-btn-weight", ""))})
	}, 400, 300).Frame()
	want := 2*f.palette().BorderWidth + 2*metric("set-btn-sm-pad") + metric("set-menu-icon") + metric("set-btn-gap") + label
	if math.Abs(float64(open.Bounds.W-want)) > 0.5 {
		t.Errorf("the open button is %v wide, want %v with its label in ui-font", open.Bounds.W, want)
	}
	// The text of the hint inherits the font of the page, the UI font, as .closed-hint sets no font of its own.
	var hint float32
	ui.NewTester(func(c *ui.Context) {
		hint, _ = c.MeasureText(0, ui.Span{Text: "설정이 닫혀 있다", Font: declared.ChromeValue("ui-font"), Size: metric("set-text-sm"), Weight: 400})
	}, 400, 300).Frame()
	text, ok := f.tester.Find("설정이 닫혀 있다")
	if !ok {
		t.Fatal("the hint has no text")
	}
	if math.Abs(float64(text.W-hint)) > 0.5 {
		t.Errorf("the text of the hint is %v wide, want %v in ui-font", text.W, hint)
	}
}
