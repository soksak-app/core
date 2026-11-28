package adapter_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
)

// TestTheWorkspaceWriterStoresTheStoredFormsBeforeTheStart writes the workspace member of a case into a configuration directory and
// reads each file back: the settings keep the diagnostic settings of the run, each project root is a folder that the run creates, and the
// plugin data is the stored form of the case.
func TestTheWorkspaceWriterStoresTheStoredFormsBeforeTheStart(t *testing.T) {
	text := `{"name": "workspace", "description": "d", "replay": true,
	  "workspace": {"settings": {"format": 1, "theme": "dark"},
	                "projects": {"format": 4, "projects": [{"id": "prj-one", "root": "$root", "spaces": [], "settings": {}}]},
	                "plugin-data": {"format": 1, "plugins": {}}},
	  "variables": {"root": {"type": "string", "example": "/project", "source": "host"}}, "steps": []}`
	file := filepath.Join(t.TempDir(), "case.json")
	if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	kase, err := pagewire.Read(file)
	if err != nil {
		t.Fatal(err)
	}
	configDir := t.TempDir()
	settings := `{"format":1,"diagnostics.log":{"lifecycle":"debug"}}`
	if err := os.WriteFile(filepath.Join(configDir, "settings.json"), []byte(settings), 0o600); err != nil {
		t.Fatal(err)
	}
	writeWorkspace(t, configDir, kase.Workspace)

	var stored map[string]any
	readStoredFile(t, filepath.Join(configDir, "settings.json"), &stored)
	if stored["theme"] != "dark" || stored["diagnostics.log"] == nil || stored["format"] != float64(1) {
		t.Fatalf("settings.json is %v, want the case theme and the diagnostic settings of the run", stored)
	}
	var projects struct {
		Format   int              `json:"format"`
		Projects []map[string]any `json:"projects"`
	}
	readStoredFile(t, filepath.Join(configDir, "projects.json"), &projects)
	root, ok := projects.Projects[0]["root"].(string)
	if projects.Format != 4 || len(projects.Projects) != 1 || !ok || filepath.IsAbs(root) == false {
		t.Fatalf("projects.json is %+v, want one project with an absolute root", projects)
	}
	if info, err := os.Stat(root); err != nil || !info.IsDir() {
		t.Fatalf("the root %q of the project is not a folder the run created: %v", root, err)
	}
	var plugins map[string]any
	readStoredFile(t, filepath.Join(configDir, "plugin-data.json"), &plugins)
	if plugins["format"] != float64(1) {
		t.Fatalf("plugin-data.json is %v, want format 1", plugins)
	}
}

// readStoredFile reads the JSON file at path into into.
func readStoredFile(t *testing.T, path string, into any) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, into); err != nil {
		t.Fatalf("decode %s: %v", path, err)
	}
}

// writeWorkspace writes the stored form of each member of the workspace of a case into the configuration directory, before the child
// starts. The settings keep the diagnostic settings that the run writes, and the root of each project is a folder that the run creates
// under the test folder (docs/spec/cases/page-wire/README.md#members).
func writeWorkspace(t *testing.T, configDir string, workspace *pagewire.Workspace) {
	t.Helper()
	if workspace == nil {
		return
	}
	if workspace.Settings != nil {
		settingsPath := filepath.Join(configDir, "settings.json")
		var stored map[string]any
		readStoredFile(t, settingsPath, &stored)
		for key, value := range workspace.Settings {
			stored[key] = value
		}
		writeStoredFile(t, settingsPath, stored)
	}
	if workspace.Projects != nil {
		list, ok := workspace.Projects["projects"].([]any)
		if !ok {
			t.Fatal("the workspace projects must hold the array projects")
		}
		for _, item := range list {
			project, ok := item.(map[string]any)
			if !ok {
				t.Fatal("a workspace project is not an object")
			}
			name, ok := project["root"].(string)
			if !ok {
				t.Fatal("a workspace project root is not a variable")
			}
			root := filepath.Join(t.TempDir(), name[1:])
			if err := os.MkdirAll(root, 0o700); err != nil {
				t.Fatal(err)
			}
			project["root"] = root
		}
		writeStoredFile(t, filepath.Join(configDir, "projects.json"), workspace.Projects)
	}
	if workspace.PluginData != nil {
		writeStoredFile(t, filepath.Join(configDir, "plugin-data.json"), workspace.PluginData)
	}
}

// writeStoredFile writes value as the JSON file at path.
func writeStoredFile(t *testing.T, path string, value any) {
	t.Helper()
	data, err := json.MarshalIndent(value, "", "  ")
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}
}
