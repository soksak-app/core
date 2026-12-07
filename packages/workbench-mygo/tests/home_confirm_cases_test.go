package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"
)

// homeConfirmCases is the file of the shared cases of the removal confirm state of the project home (docs/spec/cases/home-confirm.json,
// docs/spec/projects.md#project-home): the projects of the home, the rows that it shows, and for the parameters of each answer of
// core.home.confirm the row that then shows the confirm state.
type homeConfirmCases struct {
	Description string `json:"description"`
	Projects    []struct {
		ID         string  `json:"id"`
		Title      string  `json:"title"`
		Root       string  `json:"root"`
		Pinned     bool    `json:"pinned"`
		LastOpened float64 `json:"lastOpened"`
	} `json:"projects"`
	Rows  []string `json:"rows"`
	Cases []struct {
		Name  string `json:"name"`
		Steps []struct {
			Project *string `json:"project"`
			Answer  string  `json:"answer"`
		} `json:"steps"`
		Confirming *string `json:"confirming"`
	} `json:"cases"`
}

// contract: home.confirm.ask-and-no
func TestEachSharedHomeConfirmCaseShowsTheConfirmStateOnItsRow(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/home-confirm.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file homeConfirmCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("home-confirm.json: %v", err)
	}
	for _, item := range file.Cases {
		t.Run(item.Name, func(t *testing.T) {
			stored := &storedHost{}
			for index, project := range file.Projects {
				// Each project holds one space with one tab, whose identifiers no other project holds.
				letters := strings.Repeat(string(rune('b'+index)), 6)
				record := storedProject(tab("tab-"+letters, "notes"))
				record["activeSpaceId"] = "spc-" + letters
				record["spaces"].([]map[string]any)[0]["id"] = "spc-" + letters
				record["id"], record["title"], record["root"] = project.ID, project.Title, project.Root
				record["identity"] = "identity of " + project.Root
				record["pinned"], record["lastOpened"] = project.Pinned, project.LastOpened
				stored.projects = append(stored.projects, record)
			}
			f := newShell(t, stored)
			for _, step := range item.Steps {
				params := map[string]string{"answer": step.Answer}
				if step.Project != nil {
					params["project"] = *step.Project
				}
				f.run("core.home.confirm", params)
			}
			if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, file.Rows) {
				t.Fatalf("the home shows the rows %q, want %q", rows, file.Rows)
			}
			// A row in the confirm state draws the cancel and remove buttons in place of its × button.
			for _, row := range file.Rows {
				confirming := item.Confirming != nil && *item.Confirming == row
				if f.has("core.home.confirm", row) != confirming || f.has("core.home.confirm", row+":yes") != confirming {
					t.Fatalf("the buttons 취소 and 빼기 of %s are drawn %v, want %v", row, !confirming, confirming)
				}
				// The × button shows only on a row under the pointer or selected, so only its absence is read.
				if confirming && f.has("core.home.remove-ask", row) {
					t.Fatalf("the × button of %s is drawn in its confirm state", row)
				}
			}
		})
	}
}
