// The shared cases of the colors of a theme swatch (docs/spec/cases/settings-theme-swatch-tokens.json, docs/spec/settings.md#theme) run
// against the colors that the swatch of the settings tab draws with (NewSwatchColors): each case gives the palette of the theme of the
// window and of the theme of the swatch in its scheme, and each part is the value of its token in the theme of workbench.json.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// contract: settings.theme.swatch-takes-the-tokens
func TestEachSharedSwatchTokenCaseDrawsEachPartInTheColorOfItsToken(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/settings-theme-swatch-tokens.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string            `json:"description"`
		Parts       map[string]string `json:"parts"`
		Cases       []struct {
			Name   string `json:"name"`
			Window string `json:"window"`
			Swatch string `json:"swatch"`
			Scheme string `json:"scheme"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-theme-swatch-tokens.json: %v", err)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			palette := func(name string) (workbench.Palette, map[string]string) {
				theme, err := catalog.Theme(name)
				if err != nil {
					t.Fatal(err)
				}
				palette, err := declared.PaletteOf(*theme, c.Scheme, 0, 0)
				if err != nil {
					t.Fatal(err)
				}
				tokens := theme.Dark
				if c.Scheme == "light" {
					tokens = theme.Light
				}
				return palette, tokens
			}
			window, windowTokens := palette(c.Window)
			swatch, swatchTokens := palette(c.Swatch)
			colors := workbench.NewSwatchColors(window, swatch)
			drawn := map[string]ui.Color{
				"preview": colors.Preview, "preview-edge": colors.PreviewEdge, "rail": colors.Rail, "card": colors.Card,
				"card-edge": colors.CardEdge, "dot": colors.Dot, "chosen-edge": colors.ChosenEdge, "chosen-fill": colors.ChosenFill,
			}
			if len(drawn) != len(file.Parts) {
				t.Fatalf("the swatch draws the parts %v, the case gives %v", drawn, file.Parts)
			}
			for part, token := range file.Parts {
				got, ok := drawn[part]
				if !ok {
					t.Fatalf("the swatch draws no part %s", part)
				}
				// The chosen swatch takes its edge and its fill from the theme of the window, the preview from the theme of the swatch.
				tokens := swatchTokens
				if part == "chosen-edge" || part == "chosen-fill" {
					tokens = windowTokens
				}
				if want := ui.Hex(tokens[token]); got != want {
					t.Errorf("%s is %v, not the %s %v", part, got, token, want)
				}
			}
		})
	}
}
