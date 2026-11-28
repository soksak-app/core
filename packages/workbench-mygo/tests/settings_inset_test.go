package workbench_test

import "testing"

// The inset of the settings is the bg4 color of the theme. It fills a hovered button, a chip and a hovered theme swatch
// (.c-btn:hover, .c-chip and .c-theme:hover of the design, docs/spec/settings.md#controls). One test covers each surface.
func TestTheInsetFillOfTheSettingsIsTheBg4OfTheTheme(t *testing.T) {
	inset := themeToken(t, "midnight", "dark", "bg4")

	f := openedShell(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	button, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.create", "sets:create")
	if !ok {
		t.Fatalf("no create button of the sets page; the texts are %q", f.tester.Texts())
	}
	f.tester.Move(button.Bounds.X+button.Bounds.W/2, button.Bounds.Y+button.Bounds.H/2)
	f.settle()
	if got := f.pixelOf(button.Bounds.X+3, button.Bounds.Y+button.Bounds.H/2); !near(got, inset) {
		t.Errorf("the hovered button fill is %v, want the bg4 of the theme %v", got, inset)
	}

	g := declaredPluginPage(t, `{"component":"Chip","label":"칩","values":[{"value":"dom","label":"DOM"}],"command":"core.settings.open","remove":false},`+
		`{"component":"Theme","label":"테마","key":"theme","default":"midnight"}`)
	g.settle()
	chip, ok := exposedNode(g.tester.ElementTree(), "core.settings-tab.value-chip", "dom")
	if !ok {
		t.Fatalf("no chip dom: %q", g.tester.Texts())
	}
	if got := g.pixelOf(chip.Bounds.X+2, chip.Bounds.Y+chip.Bounds.H/2); !near(got, inset) {
		t.Errorf("the chip fill is %v, want the bg4 of the theme %v", got, inset)
	}
	swatch, ok := exposedNode(g.tester.ElementTree(), "core.settings-tab.theme", "theme:paper")
	if !ok {
		t.Fatalf("no swatch paper: %q", g.tester.Texts())
	}
	// The swatch row can end below the pane; the pane scrolls it into view, so the pointer moves over the shown swatch.
	if pane := g.box("core.settings-tab.pane", ""); swatch.Bounds.Y+swatch.Bounds.H > pane.Y+pane.H {
		g.tester.Scroll(pane.X+pane.W/2, pane.Y+pane.H/2, 0, swatch.Bounds.Y+swatch.Bounds.H-pane.Y-pane.H)
		g.settle()
		if swatch, ok = exposedNode(g.tester.ElementTree(), "core.settings-tab.theme", "theme:paper"); !ok {
			t.Fatal("no swatch paper after the scroll")
		}
	}
	g.tester.Move(swatch.Bounds.X+swatch.Bounds.W/2, swatch.Bounds.Y+swatch.Bounds.H/2)
	g.settle()
	if got := g.pixelOf(swatch.Bounds.X+2, swatch.Bounds.Y+swatch.Bounds.H/2); !near(got, inset) {
		t.Errorf("the hovered theme swatch fill is %v, want the bg4 of the theme %v", got, inset)
	}
}
