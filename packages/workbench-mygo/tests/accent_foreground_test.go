// The shared cases of the text color on an accent (docs/spec/cases/accent-foreground.json, docs/spec/settings.md#controls).
// accentForeground of packages/workbench/accent-foreground.js runs the same file, so a case is one statement that both workbenches meet.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestAccentForegroundCases(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	look, err := declared.AccentLook()
	if err != nil {
		t.Fatal(err)
	}
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "accent-foreground.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name    string `json:"name"`
			Accent  string `json:"accent"`
			Returns string `json:"returns"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			if got := hexOf(workbench.AccentForeground(ui.Hex(kase.Accent), look)); got != kase.Returns {
				t.Errorf("the text on %s is %s, want %s", kase.Accent, got, kase.Returns)
			}
		})
	}
}

// The two text colors and the luminance threshold are the declared look of the accent: AccentForeground takes them as its look and
// returns the dark color when the luminance of the accent is above the threshold, else the light color.
func TestAccentForegroundTakesTheLookPassedIn(t *testing.T) {
	look := workbench.AccentLook{Dark: ui.Hex("#000000"), Light: ui.Hex("#eeeeee"), Threshold: 0.4}
	if got := hexOf(workbench.AccentForeground(ui.Hex("#ffffff"), look)); got != "#000000" {
		t.Errorf("the text on a white accent is %s, want the dark color of the look #000000", got)
	}
	if got := hexOf(workbench.AccentForeground(ui.Hex("#000000"), look)); got != "#eeeeee" {
		t.Errorf("the text on a black accent is %s, want the light color of the look #eeeeee", got)
	}
}
