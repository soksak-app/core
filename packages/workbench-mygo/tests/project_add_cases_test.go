package workbench_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"regexp"
	"strings"
	"testing"
)

// projectAddCases is the file of the shared cases of a folder that the project home adds as a project
// (docs/spec/cases/project-add.json, docs/spec/projects.md#project-folder): the layout of its first space from the workspace grid
// of the environment, and its color for the colors that the projects of the workspace use.
type projectAddCases struct {
	Description string `json:"description"`
	Environment struct {
		Workspace json.RawMessage `json:"workspace"`
	} `json:"environment"`
	Layout json.RawMessage `json:"layout"`
	Colors []struct {
		Name  string   `json:"name"`
		Used  []string `json:"used"`
		Color string   `json:"color"`
	} `json:"colors"`
}

// issuedTab is the form of an issued tab id.
var issuedTab = regexp.MustCompile(`^tab-[a-z2-7]{6}$`)

// numberedLayout returns the members state, leader, lastCard and named of layout with each issued tab id replaced by tab-<n>, n
// counting the tabs in the order of the tree from 1.
func numberedLayout(t *testing.T, layout any) any {
	t.Helper()
	text, err := json.Marshal(layout)
	if err != nil {
		t.Fatal(err)
	}
	var members struct {
		State    json.RawMessage `json:"state"`
		Leader   json.RawMessage `json:"leader"`
		LastCard json.RawMessage `json:"lastCard"`
		Named    json.RawMessage `json:"named"`
	}
	if err := json.Unmarshal(text, &members); err != nil {
		t.Fatal(err)
	}
	var state struct {
		Root json.RawMessage `json:"root"`
	}
	if err := json.Unmarshal(members.State, &state); err != nil {
		t.Fatal(err)
	}
	var ids []string
	var walk func(raw json.RawMessage)
	walk = func(raw json.RawMessage) {
		var node struct {
			Kids []struct {
				Node json.RawMessage `json:"node"`
			} `json:"kids"`
			Data struct {
				Tabs []struct {
					ID string `json:"id"`
				} `json:"tabs"`
			} `json:"data"`
		}
		if err := json.Unmarshal(raw, &node); err != nil {
			t.Fatal(err)
		}
		for _, kid := range node.Kids {
			walk(kid.Node)
		}
		for _, tab := range node.Data.Tabs {
			ids = append(ids, tab.ID)
		}
	}
	walk(state.Root)
	numbered := string(text)
	seen := map[string]bool{}
	for index, id := range ids {
		if !issuedTab.MatchString(id) {
			t.Fatalf("the tab id %q is not an issued id", id)
		}
		if seen[id] {
			t.Fatalf("the tab id %q repeats", id)
		}
		seen[id] = true
		numbered = strings.ReplaceAll(numbered, `"`+id+`"`, fmt.Sprintf(`"tab-%d"`, index+1))
	}
	if err := json.Unmarshal([]byte(numbered), &members); err != nil {
		t.Fatal(err)
	}
	var out any
	kept, err := json.Marshal(members)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(kept, &out); err != nil {
		t.Fatal(err)
	}
	return out
}

// contract: project.add.layout-and-color
func TestEachSharedProjectAddCaseGivesTheLayoutOfTheFirstSpaceAndTheColor(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/project-add.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file projectAddCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("project-add.json: %v", err)
	}
	var environmentFile map[string]any
	if err := json.Unmarshal(environment(t), &environmentFile); err != nil {
		t.Fatal(err)
	}
	var workspace any
	if err := json.Unmarshal(file.Environment.Workspace, &workspace); err != nil {
		t.Fatal(err)
	}
	environmentFile["workspace"] = workspace
	declared, err := json.Marshal(environmentFile)
	if err != nil {
		t.Fatal(err)
	}
	var want any
	if err := json.Unmarshal(file.Layout, &want); err != nil {
		t.Fatal(err)
	}
	for _, item := range file.Colors {
		t.Run(item.Name, func(t *testing.T) {
			stored := &storedHost{environment: declared}
			for index, color := range item.Used {
				letters := strings.Repeat(string(rune('b'+index)), 6)
				record := storedProject(tab("tab-"+letters, "notes"))
				record["id"], record["root"], record["identity"] = "prj-"+letters, "/work/"+letters, "identity of /work/"+letters
				record["activeSpaceId"] = "spc-" + letters
				record["spaces"].([]map[string]any)[0]["id"] = "spc-" + letters
				record["color"] = color
				stored.projects = append(stored.projects, record)
			}
			f := newShell(t, stored)
			f.run("core.home.open-path", map[string]string{"path": "/work/added"})
			if len(stored.added) != 1 {
				t.Fatalf("the shell added %d projects, want 1", len(stored.added))
			}
			var added struct {
				Root   string `json:"root"`
				Color  string `json:"color"`
				Spaces []struct {
					Layout any `json:"layout"`
				} `json:"spaces"`
			}
			if err := json.Unmarshal(stored.added[0], &added); err != nil || len(added.Spaces) == 0 {
				t.Fatalf("the added project %s: %v", stored.added[0], err)
			}
			if added.Root != "/work/added" || added.Color != item.Color {
				t.Fatalf("the added project has the root %s and the color %s, want /work/added and %s", added.Root, added.Color, item.Color)
			}
			if got := numberedLayout(t, added.Spaces[0].Layout); !reflect.DeepEqual(got, want) {
				gotText, _ := json.Marshal(got)
				t.Fatalf("the layout is %s, want %s", gotText, file.Layout)
			}
		})
	}
}
