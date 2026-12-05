package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"strings"
	"testing"
)

// homeSelectCases is the file of the shared cases of the selected row of the project home (docs/spec/cases/home-select.json,
// docs/spec/projects.md#project-home): the projects of the home and, for each case of steps of the selection, a query and further
// steps, the selected row that core.home.open without a project opens.
type homeSelectCases struct {
	Description string `json:"description"`
	Projects    []struct {
		ID         string  `json:"id"`
		Title      string  `json:"title"`
		Root       string  `json:"root"`
		Pinned     bool    `json:"pinned"`
		LastOpened float64 `json:"lastOpened"`
	} `json:"projects"`
	Cases []struct {
		Name     string `json:"name"`
		Before   []int  `json:"before"`
		Query    string `json:"query"`
		Steps    []int  `json:"steps"`
		Selected string `json:"selected"`
	} `json:"cases"`
}

// contract: home.select.steps-and-open
func TestEachSharedHomeSelectCaseOpensItsSelectedRow(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/home-select.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file homeSelectCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("home-select.json: %v", err)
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
			for _, step := range item.Before {
				f.run("core.home.select", map[string]int{"step": step})
			}
			f.run("core.home.search", map[string]string{"query": item.Query})
			for _, step := range item.Steps {
				f.run("core.home.select", map[string]int{"step": step})
			}
			if selected := status[homeRead](t, f, "core.home").Selected; selected == nil || *selected != item.Selected {
				t.Fatalf("the selected row is %v, want %s", selected, item.Selected)
			}
			f.run("core.home.open", map[string]any{})
			if len(stored.opens) != 1 || stored.opens[0].ID != item.Selected {
				t.Fatalf("core.home.open opened %v, want %s", stored.opens, item.Selected)
			}
		})
	}
}
