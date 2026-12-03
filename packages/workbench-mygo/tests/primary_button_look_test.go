package workbench_test

import (
	"image/color"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// checkPrimaryButton asserts the primary look of the button with label: the fill is the accent rail in full, and the label glyphs
// are the accent foreground (docs/design/settings-projects-plugins.html, .c-btn.primary: background acc, border acc, color acc-fg; docs/spec/settings.md#controls).
func checkPrimaryButton(t *testing.T, f *shellFixture, label string) {
	t.Helper()
	f.settle()
	node, ok := homeButtonNode(f.tester.ElementTree(), label)
	if !ok {
		t.Fatalf("no button %s", label)
	}
	rail := themeToken(t, "midnight", "dark", "rail")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	accent := declared.AccentForeground(ui.Color{R: rail.R, G: rail.G, B: rail.B, A: rail.A})
	accentForeground := color.RGBA{R: accent.R, G: accent.G, B: accent.B, A: accent.A}
	b := node.Bounds
	fill := f.pixelOf(b.X+3, b.Y+b.H/2)
	if !closeTo(fill, rail, 2) {
		t.Errorf("the fill of %s is %v, want the accent rail %v in full", label, fill, rail)
	}
	text, ok := f.tester.Find(label)
	if !ok {
		t.Fatalf("the label %s is not drawn", label)
	}
	inked := 0
	for y := text.Y; y < text.Y+text.H; y++ {
		for x := text.X; x < text.X+text.W; x++ {
			if closeTo(f.pixelOf(x, y), accentForeground, 2) {
				inked++
			}
		}
	}
	if inked == 0 {
		t.Errorf("the label %s draws no glyph in the accent foreground %v", label, accentForeground)
	}
}

// The add button of the project home is a primary button, so its look is the shared primary look.
func TestThePrimaryHomeAddButtonFillsWithTheAccent(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	checkPrimaryButton(t, f, "새 프로젝트")
}

// The confirm state of a row draws the primary button Remove, which has the same primary look.
func TestThePrimaryConfirmButtonFillsWithTheAccent(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	checkPrimaryButton(t, f, "빼기")
}

// The open button of the closed hint is the primary button with the gear of the design, the settings icon of the title bar
// (docs/design/settings-projects-plugins.html, UI.button('Open settings',{variant:'primary', icon:'gear'})).
func TestTheClosedHintOpenButtonIsPrimaryWithTheGear(t *testing.T) {
	f := projectWithPlugins(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	button := exposedNodeOf(f, "core.settings-tab.reopen", "").Bounds
	rail := themeToken(t, "midnight", "dark", "rail")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	accent := declared.AccentForeground(ui.Color{R: rail.R, G: rail.G, B: rail.B, A: rail.A})
	accentForeground := color.RGBA{R: accent.R, G: accent.G, B: accent.B, A: accent.A}
	if fill := f.pixelOf(button.X+2, button.Y+button.H/2); !closeTo(fill, rail, 2) {
		t.Errorf("the fill of the closed hint open button is %v, want the accent rail %v in full", fill, rail)
	}
	text, ok := f.tester.Find("설정 열기")
	if !ok {
		t.Fatalf("the open button label is not drawn; texts %q", f.tester.Texts())
	}
	inked := 0
	for y := text.Y; y < text.Y+text.H; y++ {
		for x := text.X; x < text.X+text.W; x++ {
			if closeTo(f.pixelOf(x, y), accentForeground, 2) {
				inked++
			}
		}
	}
	if inked == 0 {
		t.Errorf("the open button label draws no glyph in the accent foreground %v", accentForeground)
	}
	// The gear is the first ink run of the button, before the label's ink runs: it starts inside the button and is as wide as the icon.
	runs := buttonInkRuns(f, exposedNodeOf(f, "core.settings-tab.reopen", ""))
	if len(runs) < 2 || runs[0][0] <= 0 || runs[0][1]-runs[0][0] < 10 || runs[0][1] > runs[1][0] {
		t.Errorf("the open button draws no gear before its label; ink runs %v", runs)
	}
}
