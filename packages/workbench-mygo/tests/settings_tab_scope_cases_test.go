// The shared cases of the scope of the settings tab (docs/spec/cases/settings-tab-scope.json, docs/spec/settings.md#page-head,
// docs/spec/settings.md#scope-of-a-control) run against the settings tab of the mygo workbench: each case starts a shell whose host stores
// the common settings of the file and the overrides of the file in the settings file of its project, opens that project and the look page,
// runs the command of the segment of its scope in the scope control, and compares the segments, the folder caption, the rows, the disabled
// rows, the scope marks and the command of each press of the case with the controls of core.settings-tab.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// scopeControl is a control of core.settings-tab with its command and whether it takes a press.
type scopeControl struct {
	Name     string  `json:"name"`
	Key      *string `json:"key"`
	Label    string  `json:"label"`
	On       *bool   `json:"on"`
	Value    *string `json:"value"`
	Disabled bool    `json:"disabled"`
	Command  *struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
	} `json:"command"`
}

// scopeControls returns the controls of core.settings-tab.
func scopeControls(t *testing.T, f *shellFixture) []scopeControl {
	t.Helper()
	return status[struct {
		Controls []scopeControl `json:"controls"`
	}](t, f, "core.settings-tab").Controls
}

// contract: settings.scope.shows-and-writes-the-shown-scope
func TestEachSharedScopeCaseShowsAndWritesTheShownScope(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-tab-scope.json"))
	if err != nil {
		t.Fatal(err)
	}
	type mark struct {
		Key     string         `json:"key"`
		Name    string         `json:"name"`
		Text    string         `json:"text"`
		Command *string        `json:"command"`
		Params  map[string]any `json:"params"`
	}
	type press struct {
		Key     string         `json:"key"`
		Value   any            `json:"value"`
		Command string         `json:"command"`
		Params  map[string]any `json:"params"`
	}
	var file struct {
		Description string `json:"description"`
		Project     struct {
			Title string `json:"title"`
			Root  string `json:"root"`
		} `json:"project"`
		Common    map[string]any `json:"common"`
		Overrides map[string]any `json:"overrides"`
		Segments  []string       `json:"segments"`
		Refusal   struct {
			Params map[string]any `json:"params"`
			Code   int            `json:"code"`
			Error  string         `json:"error"`
		} `json:"refusal"`
		Cases []struct {
			Name     string         `json:"name"`
			Scope    string         `json:"scope"`
			Folder   *string        `json:"folder"`
			Rows     map[string]any `json:"rows"`
			Disabled []string       `json:"disabled"`
			Marks    []mark         `json:"marks"`
			Presses  []press        `json:"presses"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("settings-tab-scope.json: %v", err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			f := newShell(t, &storedHost{common: file.Common, folderSettings: map[string]map[string]any{file.Project.Root: file.Overrides}})
			if err := f.finish("core.project.open", map[string]any{"root": file.Project.Root}); err != nil {
				t.Fatal(err)
			}
			f.run("core.settings.open", nil)
			f.run("core.settings-tab.nav", map[string]any{"page": "look"})
			// The project scope first, so that a case of the common scope shows the common scope again after the project scope.
			for _, scope := range []string{"project", c.Scope} {
				segments := []string{}
				var chosen *scopeControl
				for _, control := range scopeControls(t, f) {
					if control.Name != "core.settings-tab.scope" {
						continue
					}
					segments = append(segments, control.Label)
					if control.Command != nil && control.Command.Params["scope"] == scope {
						chosen = &control
					}
				}
				if !slices.Equal(segments, file.Segments) {
					t.Fatalf("the scope control shows %q, want %q", segments, file.Segments)
				}
				if chosen == nil {
					t.Fatalf("no segment of the scope control runs the scope %s", scope)
				}
				f.run(chosen.Command.Name, chosen.Command.Params)
			}
			var folder *string
			if node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.folder", ""); ok {
				folder = &node.Label
			}
			if fmt.Sprint(folder != nil, deref(folder)) != fmt.Sprint(c.Folder != nil, deref(c.Folder)) {
				t.Fatalf("the folder caption is %q, want %q", deref(folder), deref(c.Folder))
			}
			keys := []string{}
			for key := range c.Rows {
				keys = append(keys, key)
			}
			if rows := asJSON(t, shownRows(t, f, keys)); !reflect.DeepEqual(rows, asJSON(t, c.Rows)) {
				t.Fatalf("the rows show %v, want %v", rows, c.Rows)
			}
			// A row is disabled when every control of its setting takes no press.
			enabled, disabled := map[string]bool{}, []string{}
			for _, control := range scopeControls(t, f) {
				if control.Key == nil || !slices.Contains(keys, *control.Key) || (control.Name != "core.settings-tab.set" && control.Name != "core.settings-tab.choice") {
					continue
				}
				if _, seen := enabled[*control.Key]; !seen {
					enabled[*control.Key] = false
					disabled = append(disabled, *control.Key)
				}
				enabled[*control.Key] = enabled[*control.Key] || !control.Disabled
			}
			disabled = slices.DeleteFunc(disabled, func(key string) bool { return enabled[key] })
			if !slices.Equal(disabled, c.Disabled) {
				t.Fatalf("the disabled rows are %q, want %q", disabled, c.Disabled)
			}
			// A mark belongs to the row of the setting control before it; the reset and the chip name their setting after a prefix.
			marks, row := []mark{}, ""
			for _, control := range scopeControls(t, f) {
				if control.Key != nil && (control.Name == "core.settings-tab.set" || control.Name == "core.settings-tab.choice" || control.Name == "core.settings-tab.theme") {
					row, _, _ = strings.Cut(*control.Key, ":")
				}
				if !slices.Contains([]string{"core.settings-tab.override", "core.settings-tab.reset", "core.settings-tab.badge", "core.settings-tab.applied"}, control.Name) {
					continue
				}
				shown := mark{Key: row, Name: control.Name, Text: control.Label}
				if control.Command != nil {
					shown.Command, shown.Params = &control.Command.Name, control.Command.Params
				}
				marks = append(marks, shown)
			}
			if got, want := asJSON(t, marks), asJSON(t, c.Marks); !reflect.DeepEqual(got, want) {
				t.Fatalf("the scope marks are %v, want %v", got, want)
			}
			for _, pressed := range c.Presses {
				var target *scopeControl
				for _, control := range scopeControls(t, f) {
					if control.Key == nil || control.Command == nil {
						continue
					}
					switch {
					case control.Name == "core.settings-tab.theme" && *control.Key == "theme:"+fmt.Sprint(pressed.Value),
						control.Name == "core.settings-tab.set" && *control.Key == pressed.Key,
						control.Name == "core.settings-tab.choice" && *control.Key == pressed.Key && control.Value != nil && *control.Value == fmt.Sprint(pressed.Value):
						target = &control
					}
				}
				if target == nil {
					t.Fatalf("no control of %s takes the value %v", pressed.Key, pressed.Value)
				}
				params := map[string]any{}
				for name, value := range target.Command.Params {
					params[name] = value
				}
				// A setting control names the value that it chooses when it runs; a switch takes the state that it does not show.
				if _, ok := params["value"]; !ok && target.Name != "core.settings-tab.theme" {
					params["value"] = pressed.Value
				}
				if target.Command.Name != pressed.Command || !reflect.DeepEqual(asJSON(t, params), asJSON(t, pressed.Params)) {
					t.Fatalf("pressing %s %v runs %s %v, want %s %v", pressed.Key, pressed.Value, target.Command.Name, params, pressed.Command, pressed.Params)
				}
				f.run(target.Command.Name, params)
			}
		})
	}
}

// deref returns the text of text, or the empty text for none.
func deref(text *string) string {
	if text == nil {
		return ""
	}
	return *text
}

// contract: settings.scope.project-needs-a-selected-project
func TestTheSharedScopeRefusalRefusesTheProjectScopeWithoutAProject(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-tab-scope.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Refusal struct {
			Params map[string]any `json:"params"`
			Code   int            `json:"code"`
			Error  string         `json:"error"`
		} `json:"refusal"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("settings-tab-scope.json: %v", err)
	}
	f := newShell(t, &storedHost{})
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	params, err := json.Marshal(file.Refusal.Params)
	if err != nil {
		t.Fatal(err)
	}
	_, err = f.shell.Registry().Run("core.settings-tab.scope", params)
	var refusal *workbench.Refusal
	if !errors.As(err, &refusal) || refusal.Code != file.Refusal.Code || refusal.Message != file.Refusal.Error {
		t.Fatalf("the project scope without a project is refused with %v, want %d %q", err, file.Refusal.Code, file.Refusal.Error)
	}
	if scope := f.modal().Scope; scope != "common" {
		t.Fatalf("the tab shows the scope %q after the refusal", scope)
	}
}
