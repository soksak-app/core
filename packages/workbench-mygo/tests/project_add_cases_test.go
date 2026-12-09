package workbench_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"reflect"
	"regexp"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// projectAddCases is the file of the shared cases of a folder that the project home adds as a project
// (docs/spec/cases/project-add.json, docs/spec/projects.md#project-folder): the layout of its first space from the workspace grid
// of the environment, its color for the colors that the projects of the workspace use, and the name that the save dialog suggests.
type projectAddCases struct {
	Description string `json:"description"`
	Environment struct {
		Workspace json.RawMessage `json:"workspace"`
	} `json:"environment"`
	Layout        json.RawMessage `json:"layout"`
	SuggestedName string          `json:"suggestedName"`
	Colors        []struct {
		Name  string   `json:"name"`
		Used  []string `json:"used"`
		Color string   `json:"color"`
	} `json:"colors"`
	OpenColors []struct {
		Name   string  `json:"name"`
		Color  *string `json:"color"`
		Opened *string `json:"opened"`
		Error  *string `json:"error"`
	} `json:"openColors"`
}

// issuedTab is the form of an issued tab id.
var issuedTab = regexp.MustCompile(`^tab-[a-z2-7]{6}$`)

// numberedLayout returns layout with each issued tab id replaced by tab-<n>, n counting the tabs in the order of the tree from 1.
func numberedLayout(t *testing.T, layout any) any {
	t.Helper()
	text, err := json.Marshal(layout)
	if err != nil {
		t.Fatal(err)
	}
	var members struct {
		State struct {
			Root json.RawMessage `json:"root"`
		} `json:"state"`
	}
	if err := json.Unmarshal(text, &members); err != nil {
		t.Fatal(err)
	}
	state := members.State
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
	var out any
	if err := json.Unmarshal([]byte(numbered), &out); err != nil {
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
			stored := &storedHost{environment: declared, savePath: "/work/added"}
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
			f.run("core.home.add", nil)
			if !reflect.DeepEqual(stored.saves, []string{file.SuggestedName}) {
				t.Fatalf("the add showed the save dialogs %q, want one that suggests %q", stored.saves, file.SuggestedName)
			}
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

// contract: project.open.color
func TestEachSharedOpenColorCaseGivesTheColorOfProjectOpenOrItsRefusal(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/project-add.json")
	if err != nil {
		t.Fatal(err)
	}
	var file projectAddCases
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("project-add.json: %v", err)
	}
	for _, item := range file.OpenColors {
		t.Run(item.Name, func(t *testing.T) {
			stored := &storedHost{}
			f := newShell(t, stored)
			params := map[string]string{"root": "/work/opened"}
			if item.Color != nil {
				params["color"] = *item.Color
			}
			err := f.finish("core.project.open", params)
			if item.Error != nil {
				var refusal *workbench.Refusal
				if !errors.As(err, &refusal) || refusal.Code != workbench.InvalidParams || refusal.Message != *item.Error {
					t.Fatalf("the open answered %v, want the invalid params %q", err, *item.Error)
				}
				if len(stored.projects) != 0 {
					t.Fatalf("the refused open stored %v", stored.projects)
				}
				return
			}
			if err != nil || len(stored.projects) != 1 || item.Opened == nil || stored.projects[0]["color"] != *item.Opened {
				t.Fatalf("the open answered %v and stored %v, want the color %v", err, stored.projects, item.Opened)
			}
		})
	}
}
