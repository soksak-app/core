package workbench_test

import (
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A row of Installed starts with the Mark of its plugin: the square in the colour of the plugin id (docs/spec/projects.md#mark). The
// sample lies 3 points inside the start of the row after its padding set-plugin-row-pad-x, at its middle, inside the square of 28 points.
func TestAnInstalledRowStartsWithTheMarkOfItsPlugin(t *testing.T) {
	f := categoryShell(t, enabledPlugins("card"), settingsWithTerminal)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.tester.Frame()
	row := f.box("core.settings-tab.plugin-row", "card")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	padX, _ := declared.Metric("set-plugin-row-pad-x")
	x, y := row.X+float32(padX)+3, row.Y+row.H/2
	got := f.pixelOf(x, y)
	want := markRGB("card")
	for channel, value := range []uint8{got.R, got.G, got.B} {
		if d := float64(value) - want[channel]; d > 2 || d < -2 {
			t.Fatalf("the start of the row of card at %v, %v is %v, want the mark colour %v of the id card", x, y, got, want)
		}
	}
}

// The letter of a Mark is drawn in mark-fg, white, in every theme (docs/spec/projects.md#mark). The dark mode of midnight has a dark
// card colour, so a letter in the card colour has no light pixel.
func TestTheLetterOfAMarkIsMarkFgInADarkTheme(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	for _, project := range f.host.projects {
		title := project["title"].(string)
		letter, ok := f.tester.Find(strings.ToUpper(title[:1]))
		if !ok {
			t.Fatalf("the home shows %q, without the mark of %s", f.tester.Texts(), title)
		}
		light := false
		for x := letter.X; x < letter.X+letter.W && !light; x++ {
			for y := letter.Y; y < letter.Y+letter.H; y++ {
				if p := f.pixelOf(x, y); p.R > 230 && p.G > 230 && p.B > 230 {
					light = true
					break
				}
			}
		}
		if !light {
			t.Fatalf("the letter of the mark of %s at %+v has no pixel of mark-fg #ffffff", title, letter)
		}
	}
}

// The letter of a Mark has the size set-text-sm, which the size setting does not change (docs/spec/projects.md#mark): its height is the
// same at the size 13 and at the size 20.
func TestTheLetterOfAMarkKeepsSetTextSmAtEverySize(t *testing.T) {
	f, _, _ := homeOfTwoProjects(t)
	title := f.host.projects[0]["title"].(string)
	letter, ok := f.tester.Find(strings.ToUpper(title[:1]))
	if !ok {
		t.Fatalf("the home shows %q, without the mark of %s", f.tester.Texts(), title)
	}
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"size": 20}, "scope": "common"})
	f.settle()
	larger, ok := f.tester.Find(strings.ToUpper(title[:1]))
	if !ok {
		t.Fatalf("the home at size 20 shows %q, without the mark of %s", f.tester.Texts(), title)
	}
	if larger.H != letter.H {
		t.Fatalf("the letter of the mark of %s is %v high at size 13 and %v at size 20, want the height of set-text-sm at both", title, letter.H, larger.H)
	}
}
