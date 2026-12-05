package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"
)

// projectCloneCases is the file of the shared cases of the clone of a git address that the project home imports
// (docs/spec/cases/project-clone.json, docs/spec/projects.md#project-folder): the destination that the folder dialog chooses, and
// for each address the target of its clone or the error that refuses it.
type projectCloneCases struct {
	Description string `json:"description"`
	Destination string `json:"destination"`
	Addresses   []struct {
		Name    string `json:"name"`
		Address string `json:"address"`
		Target  string `json:"target"`
		Error   string `json:"error"`
	} `json:"addresses"`
}

// contract: project.clone.target-and-refusals
func TestEachSharedProjectCloneCaseGivesTheTargetOrTheRefusalOfItsAddress(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/project-clone.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file projectCloneCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("project-clone.json: %v", err)
	}
	// The folder dialog of the test host chooses /chosen (shell_test.go).
	if file.Destination != "/chosen" {
		t.Fatalf("project-clone.json: the destination is %s, and the folder dialog of the test host chooses /chosen", file.Destination)
	}
	for _, item := range file.Addresses {
		t.Run(item.Name, func(t *testing.T) {
			if (item.Target == "") == (item.Error == "") {
				t.Fatalf("the case %s has neither one target nor one error", item.Name)
			}
			f := newShell(t, &storedHost{cloneRefused: errString("the test host refuses the clone")})
			f.settle()
			runRefused(f, "core.home.clone", map[string]string{"address": item.Address})
			shown := f.shownErrors()
			var want []map[string]string
			wantShown := []string{item.Error}
			if item.Target != "" {
				want = []map[string]string{{"address": strings.TrimSpace(item.Address), "target": item.Target}}
				wantShown = []string{"the test host refuses the clone"}
			}
			if !reflect.DeepEqual(f.host.clones, want) || !reflect.DeepEqual(shown, wantShown) {
				t.Fatalf("the clone ran %v and showed %q, want %v and %q", f.host.clones, shown, want, wantShown)
			}
		})
	}
}
