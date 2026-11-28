package workbench_test

import "testing"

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

// The text of the closed hint is the token fg2 of the theme, as the design's `.closed-hint` draws it (settings-36 11.html). Its glyph
// pixels match fg2 within 2 per channel and none match muted within 2; anti-aliased edges match muted within 6.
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
	muted := themeToken(t, "midnight", "dark", "muted")
	drawnFg2, drawnMuted := 0, 0
	for y := text.Y; y < text.Y+text.H; y++ {
		for x := text.X; x < text.X+text.W; x++ {
			pixel := f.pixelOf(x, y)
			if closeTo(pixel, fg2, 2) {
				drawnFg2++
			}
			if closeTo(pixel, muted, 2) {
				drawnMuted++
			}
		}
	}
	if drawnFg2 == 0 || drawnMuted > 0 {
		t.Fatalf("the closed hint text draws fg2 %v: %d pixels, muted %v: %d pixels; want fg2 only", fg2, drawnFg2, muted, drawnMuted)
	}
}
