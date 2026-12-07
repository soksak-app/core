// The shared cases of the effective look (docs/spec/cases/look-settings.json, docs/spec/settings.md#values) run against the shell of the
// mygo workbench: each case starts a shell whose host stores the common settings of the case, and the theme that the shell sends with
// setTheme gives the radius of a card, the half gap, the font of the window and the base text size of the case.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strconv"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// effectiveLook is the look of a case of look-settings.json.
type effectiveLook struct {
	Radius  float64 `json:"radius"`
	HalfGap float64 `json:"halfGap"`
	Font    string  `json:"font"`
	Size    float64 `json:"size"`
}

// themeLength returns the number of the length token name in px, such as 10px.
func themeLength(name, text string) (float64, error) {
	number, ok := strings.CutSuffix(text, "px")
	if !ok {
		return 0, fmt.Errorf("the theme token %s is %q, not a length in px", name, text)
	}
	value, err := strconv.ParseFloat(number, 64)
	if err != nil {
		return 0, fmt.Errorf("the theme token %s is %q, not a length in px", name, text)
	}
	return value, nil
}

// contract: settings.look.sets-the-measures
func TestEachSharedLookSettingsCaseGivesTheLookOfItsStoredSettings(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "look-settings.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name     string         `json:"name"`
			Settings map[string]any `json:"settings"`
			Look     effectiveLook  `json:"look"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("look-settings.json: %v", err)
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			stored := &storedHost{common: c.Settings}
			newShell(t, stored)
			var theme struct {
				Tokens map[string]string `json:"tokens"`
			}
			if err := json.Unmarshal(stored.theme, &theme); err != nil {
				t.Fatalf("setTheme took %s: %v", stored.theme, err)
			}
			var look effectiveLook
			for _, length := range []struct {
				name  string
				value *float64
			}{{"--r", &look.Radius}, {"--half-gap", &look.HalfGap}, {"--size", &look.Size}} {
				if *length.value, err = themeLength(length.name, theme.Tokens[length.name]); err != nil {
					t.Fatal(err)
				}
			}
			look.Font = "no font of the stack " + theme.Tokens["--font"]
			for _, font := range catalog.Fonts {
				if font.Stack == theme.Tokens["--font"] {
					look.Font = font.ID
				}
			}
			if !reflect.DeepEqual(look, c.Look) {
				t.Fatalf("the look is %+v, want %+v", look, c.Look)
			}
		})
	}
}
