// The shared cases of the note of a tab (docs/spec/cases/tab-notes.json, docs/spec/activity.md#note). tabNote of
// packages/workbench/activity.js runs the same cases, so a case is one statement that the workbenches meet.
package workbench_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheNoteOfATabMeetsTheSharedCases(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "tab-notes.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name     string                     `json:"name"`
			Plugin   string                     `json:"plugin"`
			Tab      string                     `json:"tab"`
			Statuses []workbench.ActivityStatus `json:"statuses"`
			Returns  struct {
				Note  *string `json:"note"`
				Error *string `json:"error"`
			} `json:"returns"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("tab-notes.json holds no cases")
	}
	for _, kase := range file.Cases {
		t.Run(kase.Name, func(t *testing.T) {
			want, failure := "", ""
			if kase.Returns.Note != nil {
				want = *kase.Returns.Note
			}
			if kase.Returns.Error != nil {
				failure = *kase.Returns.Error
			}
			got, err := workbench.TabNote(kase.Plugin, kase.Tab, kase.Statuses)
			given := ""
			if err != nil {
				given = err.Error()
			}
			if got != want || given != failure {
				t.Fatalf("the note is %q with the error %q, want %q with %q", got, given, want, failure)
			}
		})
	}
}
