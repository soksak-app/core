package workbench_test

import (
	"bytes"
	"context"
	"encoding/json"
	"os"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// projectCloneProgressCases is the file of the shared cases of the progress line of a clone (docs/spec/cases/project-clone-progress.json,
// docs/spec/projects.md#project-folder): the address of the clone, the destination that the folder dialog chooses, and for each case
// the lines that git writes while the clone runs and the progress line that the home then shows.
type projectCloneProgressCases struct {
	Description string `json:"description"`
	Address     string `json:"address"`
	Destination string `json:"destination"`
	Cases       []struct {
		Name  string   `json:"name"`
		Lines []string `json:"lines"`
		Shown *string  `json:"shown"`
	} `json:"cases"`
}

// contract: project.clone.progress-line
func TestEachSharedProjectCloneProgressCaseShowsItsLine(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/project-clone-progress.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file projectCloneProgressCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("project-clone-progress.json: %v", err)
	}
	// The folder dialog of the test host chooses /chosen (shell_test.go).
	if file.Destination != "/chosen" {
		t.Fatalf("project-clone-progress.json: the destination is %s, and the folder dialog of the test host chooses /chosen", file.Destination)
	}
	for _, item := range file.Cases {
		t.Run(item.Name, func(t *testing.T) {
			// The clone waits at the gate until the test has sent the lines of git and read the home.
			release := newGate()
			stored := &storedHost{extra: map[string]workbench.HostCall{
				"projectClone": func(_ context.Context, argument json.RawMessage) (any, error) {
					var request map[string]string
					if err := json.Unmarshal(argument, &request); err != nil {
						return nil, err
					}
					release.wait()
					return map[string]string{"root": request["target"], "identity": "identity of " + request["target"]}, nil
				},
			}}
			f := newShell(t, stored)
			f.run("core.home.clone", map[string]string{"address": file.Address})
			for _, line := range item.Lines {
				f.shell.Event("project-clone", []any{map[string]any{"line": line}})
			}
			f.settle()
			var shown []string
			if f.has("core.home.clone-progress", "") {
				for _, line := range item.Lines {
					if slices.Contains(f.tester.Texts(), line) {
						shown = append(shown, line)
					}
				}
				if len(shown) != 1 {
					t.Fatalf("the progress line shows the lines %q of %q, not one; the texts are %q", shown, item.Lines, f.tester.Texts())
				}
			}
			var want []string
			if item.Shown != nil {
				want = []string{*item.Shown}
			}
			if !slices.Equal(shown, want) {
				t.Fatalf("the home shows the progress line %q while the clone runs, want %q", shown, want)
			}
			release.open()
			f.settle()
			if f.has("core.home.clone-progress", "") {
				t.Fatal("the home shows a progress line after the clone answered")
			}
		})
	}
}
