package workbench_test

import "testing"

// fg2Glyphs counts the pixels of a label box that match the token fg2 within 2 per channel. A glyph drawn in fg2 has fully covered pixels
// of that color; a glyph drawn in muted has none, because its edges blend with the background and never reach fg2.
func fg2Glyphs(t *testing.T, f *shellFixture, label string) (int, bool) {
	if _, ok := f.tester.Find(label); !ok {
		return 0, false
	}
	box := revealText(f, label)
	fg2 := themeToken(t, "midnight", "dark", "fg2")
	count := 0
	for y := box.Y; y < box.Y+box.H; y++ {
		for x := box.X; x < box.X+box.W; x++ {
			if closeTo(f.pixelOf(x, y), fg2, 2) {
				count++
			}
		}
	}
	return count, true
}

// The default states of the settings controls draw the token fg2, as the design draws them (settings-36 11.html: .c-nav-i, .c-seg-b,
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
