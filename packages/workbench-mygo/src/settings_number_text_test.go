package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// numberTextCases is the cases file of the texts of numbers, which the settings tab of the web host runs too.
type numberTextCases struct {
	Cases []struct {
		Sent string `json:"sent"`
		Text string `json:"text"`
	} `json:"cases"`
}

// TestTheSettingsTabWritesEachNumberAsJavaScriptDoes reads the number of each case and finds the text of JavaScript in the text of a
// control value and of a declared value (docs/spec/settings.md#controls).
// contract: settings.number-texts-are-the-javascript-texts
func TestTheSettingsTabWritesEachNumberAsJavaScriptDoes(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "number-texts.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file numberTextCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) < 8 {
		t.Fatalf("number-texts.json holds %d cases, fewer than eight", len(file.Cases))
	}
	for _, each := range file.Cases {
		var number float64
		if err := json.Unmarshal([]byte(each.Sent), &number); err != nil {
			t.Fatal(err)
		}
		if got := valueText(number); got != each.Text {
			t.Errorf("valueText(%s) = %q, want %q", each.Sent, got, each.Text)
		}
		if got := declaredText(number); got != each.Text {
			t.Errorf("declaredText(%s) = %q, want %q", each.Sent, got, each.Text)
		}
	}
}
