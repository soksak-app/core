package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"
)

// homeSearchCases is the file of the shared cases of the project home search (docs/spec/cases/home-search.json,
// docs/spec/projects.md#project-home): the projects of the home and, for each query, the ids of the rows in the order shown and the
// line that stands in their place.
type homeSearchCases struct {
	Description string `json:"description"`
	Projects    []struct {
		ID         string  `json:"id"`
		Title      string  `json:"title"`
		Root       string  `json:"root"`
		Pinned     bool    `json:"pinned"`
		LastOpened float64 `json:"lastOpened"`
	} `json:"projects"`
	Cases []struct {
		Name  string   `json:"name"`
		Query string   `json:"query"`
		Rows  []string `json:"rows"`
		Line  *string  `json:"line"`
	} `json:"cases"`
}

// homeSearchLines are the elements of the lines that stand in place of the rows, by the name of the line in the case file.
var homeSearchLines = []struct{ line, element string }{
	{"path", "core.home.path"},
	{"clone", "core.home.clone"},
	{"no-results", "core.home.no-results"},
}

// contract: home.search.rows-and-line
func TestEachSharedHomeSearchCaseShowsItsRowsAndItsLine(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/home-search.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file homeSearchCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("home-search.json: %v", err)
	}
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
	for _, item := range file.Cases {
		t.Run(item.Name, func(t *testing.T) {
			f.run("core.home.search", map[string]string{"query": item.Query})
			if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, item.Rows) {
				t.Fatalf("the rows are %q, want %q", rows, item.Rows)
			}
			var drawn []string
			for _, line := range homeSearchLines {
				if f.has(line.element, "") {
					drawn = append(drawn, line.line)
				}
			}
			var want []string
			if item.Line != nil {
				want = []string{*item.Line}
			}
			if !slices.Equal(drawn, want) {
				t.Fatalf("the lines %q are drawn, want %q", drawn, want)
			}
		})
	}
}
