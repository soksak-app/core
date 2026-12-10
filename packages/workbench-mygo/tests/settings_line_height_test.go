package workbench_test

import (
	"math"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The settings tab draws its text at the line height of the chrome, as the body of the web page and of the design (font 13px/1.5 of the
// design, line-height of workbench.json) gives every line of the tab: the name line of a theme swatch is set-text-xs times line-height,
// in whole points
// (docs/spec/settings.md#pages).
func TestTheSettingsTabDrawsItsLinesAtTheChromeLineHeight(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	// The swatch is the radio core.settings-tab.theme of its theme, which shows its preview and its name as its children
	// (settingsThemeSwatch, F1987-40.03), so it is found by its element and not as the leaf labelled slate, its name.
	swatch, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.theme", "theme:slate")
	if !ok {
		t.Fatalf("no theme swatch slate: %q", f.tester.Texts())
	}
	number := func(name string) float32 { return float32(declared.ChromeNumber(name, "px")) }
	bw := f.palette().BorderWidth
	// The line box takes the whole points of the size times the line height, as WebKit draws the web tab (67 points there).
	line := float32(math.Floor(float64(number("set-text-xs")) * declared.ChromeNumber("line-height", "")))
	want := 2*bw + 2*number("theme-swatch-pad") + number("theme-box-h") + number("theme-swatch-gap") + line
	if math.Abs(float64(swatch.Bounds.H-want)) > 0.1 {
		t.Errorf("the swatch slate is %v high, want its parts and a name line of %v, %v", swatch.Bounds.H, line, want)
	}
}
