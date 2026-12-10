package workbench

import (
	"encoding/json"
	"math"
	"os"
	"strings"
	"testing"
)

// The settings tab and the project home are in no card and in no frame chrome (docs/spec/text-size.md#rendering): a text metric of them
// whose name ends in -at-base is the size setting times the metric over text-base, any other text metric is a length, and no text size
// factor scales either, as the case docs/spec/cases/settings-text-size.json gives them, as the page and gpuikit read it.
// contract: settings-text-size.every-case
func TestTheSettingsTextsAreTheirMetricsAtNoTextSizeFactor(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/settings-text-size.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Name           string
			Size, TextSize float64
			Texts          map[string]float64
		}
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("settings-text-size.json has no case")
	}
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatalf("the declarations are refused: %v", err)
	}
	m, err := readMetrics(declared)
	if err != nil {
		t.Fatalf("the metrics are refused: %v", err)
	}
	for _, at := range file.Cases {
		// Set writes each change through the save sink, which the shell gives its store (shell.go); the case reads only the values.
		store, err := NewSettingsStore(nil, func(string, map[string]any, []string, func()) {})
		if err != nil {
			t.Fatalf("the settings store is refused: %v", err)
		}
		if err := store.Set(map[string]any{"size": at.Size, "textSize": at.TextSize}, "common"); err != nil {
			t.Fatalf("%s: the settings are refused: %v", at.Name, err)
		}
		s := &Shell{settings: store, options: ShellOptions{Declared: declared}, metrics: m}
		s.text = NewTextSize(shellText{s}, nil)
		for name, want := range at.Texts {
			var got float32
			if strings.HasSuffix(name, "-at-base") {
				got = s.textAt(float32(declared.ChromeNumber(name, "")))
			} else {
				got = s.settingsText(name)
			}
			if math.Abs(float64(got)-want) > 1e-3 {
				t.Errorf("%s: %s at size %v and text size %v = %v, want %v", at.Name, name, at.Size, at.TextSize, got, want)
			}
		}
	}
}
