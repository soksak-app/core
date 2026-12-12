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
	f.tester.SetScale(tokenScale)
	if tokenPixels(f, text, accentForeground) == 0 {
		t.Errorf("the label %s draws no glyph in the accent foreground %v", label, accentForeground)
	}
}

// The add button of the project home is a primary button, so its look is the shared primary look.
func TestThePrimaryHomeAddButtonFillsWithTheAccent(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	checkPrimaryButton(t, f, "새 프로젝트")
}

// The confirm state of a project removal draws the remove button as the danger button, not primary (docs/spec/projects.md, F1987-34.21).
func TestTheConfirmRemovalButtonDrawsTheDangerLook(t *testing.T) {
	f, alpha, _ := twoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.run("core.projects.browse", nil)
	selectRow(t, f, alpha)
	f.run("core.home.confirm", map[string]string{"project": alpha, "answer": "ask"})
	f.settle()
	button, ok := homeButtonNode(f.tester.ElementTree(), "빼기")
	if !ok {
		t.Fatal("no button 빼기")
	}
	palette := f.palette()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	share := declared.ChromeNumber("set-danger-edge-mix", "%") / 100
	blend := func(a, b uint8) uint8 { return uint8(float64(a)*share + float64(b)*(1-share) + 0.5) }
	dangerEdge := color.RGBA{blend(palette.No.R, palette.Edge.R), blend(palette.No.G, palette.Edge.G), blend(palette.No.B, palette.Edge.B), 255}
	if got := f.pixelOf(button.Bounds.X+button.Bounds.W/2, button.Bounds.Y+0.5); !closeTo(got, dangerEdge, 2) {
		t.Errorf("the edge of 빼기 is %v, want the danger edge %v", got, dangerEdge)
	}
	if got, want := f.pixelOf(button.Bounds.X+3, button.Bounds.Y+button.Bounds.H/2), (color.RGBA{palette.Bg2.R, palette.Bg2.G, palette.Bg2.B, 255}); !closeTo(got, want, 2) {
		t.Errorf("the fill of 빼기 is %v, want the secondary background %v", got, want)
	}
	text, ok := f.tester.Find("빼기")
	if !ok {
		t.Fatal("the label 빼기 is not drawn")
	}
	f.tester.SetScale(tokenScale)
	if tokenPixels(f, text, color.RGBA{palette.No.R, palette.No.G, palette.No.B, 255}) == 0 {
		t.Errorf("the label 빼기 draws no glyph in the danger foreground %v", palette.No)
	}
}
