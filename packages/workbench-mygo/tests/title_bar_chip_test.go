package workbench_test

import (
	"image/color"
	"testing"
)

// A press on a project tab while the settings tab is open brings the work screen to the front and keeps the settings tab open behind it
// (docs/spec/settings.md#opening-and-closing). The settings tab is then not in front, and its chip stays in the title bar.
func TestAProjectTabPressKeepsTheSettingsTabOpenBehindIt(t *testing.T) {
	f, first, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	f.click("core.project-tab", first)
	f.settle()
	if f.tabStatus() == nil {
		t.Fatal("a press on a project tab closed the settings tab")
	}
	if f.has("core.settings-tab", "") {
		t.Fatal("the settings tab stays in front after a press on a project tab")
	}
	if !f.has("core.settings-tab.chip", "") {
		t.Fatal("the settings chip left the title bar while the settings tab stays open")
	}
}

// The settings chip has no visible border while the tab is behind: the design .tchip border is transparent. The left edge of the chip, at
// its middle, shows no edge token.
func TestTheSettingsChipHasNoEdgeBorderBehindTheTab(t *testing.T) {
	f, first, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.click("core.project-tab", first)
	f.settle()
	chip := element(t, f.tester, "core.settings-tab.chip", "")
	edge := f.palette().Edge
	edgeRGBA := color.RGBA{edge.R, edge.G, edge.B, 255}
	mid := chip.Bounds.Y + chip.Bounds.H/2
	if got := f.pixelOf(chip.Bounds.X, mid); got == edgeRGBA {
		t.Fatalf("the left edge of the settings chip behind the tab is the edge token %v, want no border", edgeRGBA)
	}
}

// The settings chip is the .tchip of the design: 24 points high (title-bar-chip-h).
func TestTheSettingsChipIsTheDesignHeight(t *testing.T) {
	f, _, _ := twoProjects(t)
	f.run("core.settings.open", nil)
	f.settle()
	chip := element(t, f.tester, "core.settings-tab.chip", "")
	if chip.Bounds.H != 24 {
		t.Fatalf("the settings chip is %v points high, want the design .tchip height 24", chip.Bounds.H)
	}
}

// The tools of the title bar are 2 points apart (the design .tb-tools gap): the bell follows the settings tool with that gap.
func TestTheTitleToolsGapIsTheDesignTwo(t *testing.T) {
	f, _, _ := twoProjects(t)
	settings := element(t, f.tester, "core.chrome.settings", "")
	bell := element(t, f.tester, "core.chrome.notices", "")
	gap := bell.Bounds.X - (settings.Bounds.X + settings.Bounds.W)
	if gap < 1.5 || gap > 2.5 {
		t.Fatalf("the bell follows the settings tool with a gap of %v points, want the design gap 2", gap)
	}
}

// The separator between the side switches and the settings tool is 14 points high (the design .tb-sep), centred on the tools: the
// token line2 is absent 9 points above the centre, where a 22 point separator would stand.
func TestTheTitleSeparatorIsFourteenPointsHigh(t *testing.T) {
	f, _, _ := twoProjects(t)
	bottom := element(t, f.tester, "core.chrome.bottom", "")
	settings := element(t, f.tester, "core.chrome.settings", "")
	line := f.palette().Line2
	token := color.RGBA{line.R, line.G, line.B, 255}
	x := (bottom.Bounds.X + bottom.Bounds.W + settings.Bounds.X) / 2
	centre := settings.Bounds.Y + settings.Bounds.H/2
	if got := f.pixelOf(x, centre-9); got == token {
		t.Fatalf("the separator reaches 9 points above the centre of the tools, want a 14 point separator")
	}
	if got := f.pixelOf(x, centre-5); got != token {
		t.Fatalf("no separator at 5 points above the centre of the tools: %v, want %v", got, token)
	}
}

// The title bar has the design right padding of 8 points (title-bar-pad-r): the bell ends 8 points before the bar's right edge.
func TestTheTitleBarRightPaddingIsTheDesignEight(t *testing.T) {
	f, _, _ := twoProjects(t)
	bar := element(t, f.tester, "core.chrome.bar", "")
	bell := element(t, f.tester, "core.chrome.notices", "")
	right := (bar.Bounds.X + bar.Bounds.W) - (bell.Bounds.X + bell.Bounds.W)
	if right < 7.5 || right > 8.5 {
		t.Fatalf("the bell ends %v points before the right edge of the title bar, want the design padding 8", right)
	}
}

// core.plugins.browse and core.plugins.show-updates bring the settings tab to the front with the page Installed, also while the tab
// is open behind the work screen, as core.settings.open does (docs/spec/settings.md#opening-and-closing).
func TestBrowsingPluginsBringsTheSettingsTabBehindTheWorkScreenToTheFront(t *testing.T) {
	for _, command := range []string{"core.plugins.browse", "core.plugins.show-updates"} {
		t.Run(command, func(t *testing.T) {
			f, first, _ := twoProjects(t)
			f.run("core.settings.open", nil)
			f.settle()
			f.click("core.project-tab", first)
			f.settle()
			f.run(command, nil)
			f.settle()
			if !f.has("core.settings-tab", "") {
				t.Fatalf("%s left the settings tab behind the work screen", command)
			}
		})
	}
}
