package workbench_test

import (
	"testing"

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

// The text of the closed hint is the token fg2 of the theme, as the design's `.closed-hint` draws it (settings-36 11.html). Some pixel of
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
