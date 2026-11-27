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
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			if got := hexOf(declared.AccentForeground(ui.Hex(kase.Accent))); got != kase.Returns {
				t.Errorf("the text on %s is %s, want %s", kase.Accent, got, kase.Returns)
			}
		})
	}
}
