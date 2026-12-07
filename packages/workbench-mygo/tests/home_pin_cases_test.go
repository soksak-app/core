package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"
)

// homePinCases is the file of the shared cases of the pin button of the project home (docs/spec/cases/home-pin.json,
// docs/spec/projects.md#project-home): the projects of the home, and for the rows whose pin button each case presses the pinned
// projects and the rows in the order shown.
type homePinCases struct {
	Description string `json:"description"`
	Projects    []struct {
		ID         string  `json:"id"`
		Title      string  `json:"title"`
		Root       string  `json:"root"`
		Pinned     bool    `json:"pinned"`
		LastOpened float64 `json:"lastOpened"`
	} `json:"projects"`
	Cases []struct {
		Name    string   `json:"name"`
		Presses []string `json:"presses"`
		Pinned  []string `json:"pinned"`
		Rows    []string `json:"rows"`
	} `json:"cases"`
}

// contract: home.pin.presses
func TestEachSharedHomePinCasePinsTheRowsOfItsPresses(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/home-pin.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file homePinCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("home-pin.json: %v", err)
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
			for _, id := range item.Presses {
				f.run("core.home.pin", map[string]string{"project": id})
			}
			if rows := status[homeRead](t, f, "core.home").Rows; !slices.Equal(rows, item.Rows) {
				t.Fatalf("the home shows the rows %q, want %q", rows, item.Rows)
			}
			pinned := []string{}
			for _, project := range status[[]map[string]any](t, f, "core.projects") {
				if project["pinned"] == true {
					pinned = append(pinned, project["id"].(string))
				}
			}
			slices.Sort(pinned)
			if !slices.Equal(pinned, item.Pinned) {
				t.Fatalf("core.projects reports the pinned projects %q, want %q", pinned, item.Pinned)
			}
		})
	}
}
