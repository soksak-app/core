package tests

import (
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// installCase is one case of the install declaration table: an icon or a shortcut of a settings item that install checks.
type installCase struct {
	ID           string          `json:"id"`
	Manifest     json.RawMessage `json:"manifest"`
	Accepted     bool            `json:"accepted"`
	Error        string          `json:"error"`
	PackageFiles []string        `json:"packageFiles"`
}

// installCases reads the install declaration table of docs/spec/cases, which no package owns.
func installCases(t *testing.T) []installCase {
	t.Helper()
	_, here, _, _ := runtime.Caller(0)
	data, err := os.ReadFile(filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "docs", "spec", "cases", "install-declarations.json"))
	if err != nil {
		t.Fatal(err)
	}
	var table struct {
		Cases []installCase `json:"cases"`
	}
	if err := json.Unmarshal(data, &table); err != nil {
		t.Fatal(err)
	}
	if len(table.Cases) == 0 {
		t.Fatal("the manifest case table holds no case")
	}
	return table.Cases
}

// installIndexForRelease writes a registry index whose plugin probe 0.2.0 is the release at path with sum, and returns its path.
func installIndexForRelease(t *testing.T, path, sum string) string {
	t.Helper()
	dir := t.TempDir()
	writeTree(t, dir, map[string]string{
		"index.json": jsonText(t, map[string]any{"format": 4, "sidecars": []any{}, "packs": []any{},
			"revoked": map[string]any{"plugins": []any{}, "sidecars": []any{}},
			"plugins": []any{map[string]any{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe",
				"description": "검사용 plugin.", "license": "MIT", "repository": "https://github.com/soksak-app/probe",
				"maker": "soksak", "categories": []any{}, "updated": "2026-11-28", "installs": 7,
				"versions": []any{map[string]any{"version": "0.2.0",
					"release": map[string]any{"url": "file://" + path, "sha256": sum},
					"engines": map[string]any{"soksak": "^0.0.2"}, "sidecars": map[string]any{}, "plugins": map[string]any{}}}}}}),
	})
	return filepath.Join(dir, "index.json")
}

// contract: plugin.install.replays-the-install-declarations
func TestPluginInstallReplaysTheInstallDeclarations(t *testing.T) {
	for _, c := range installCases(t) {
		t.Run(c.ID, func(t *testing.T) {
			dir := t.TempDir()
			writeTree(t, dir, map[string]string{
				"package.json": jsonText(t, map[string]any{"name": "@scope/plugin-probe", "version": "0.2.0",
					"engines": map[string]any{"soksak": "^0.0.2"}, "files": c.PackageFiles}),
				"plugin.json": string(c.Manifest),
			})
			for _, file := range c.PackageFiles {
				if file != "plugin.json" {
					writeTree(t, dir, map[string]string{file + "*": ""}) // executable, so a plugin program file of an accepted case runs
				}
			}
			release := support.PackRelease(t, dir, t.TempDir())
			config := t.TempDir()
			runJSON(t, "registry", "use", installIndexForRelease(t, release["release"], release["sha256"]), "--config-dir", config)
			code, _, stderr := run("plugin", "install", "probe", "--config-dir", config)
			installed := exists(filepath.Join(config, "plugins", "installed.json"))
			if c.Accepted {
				// The index holds no dependency of the plugin, so an accepted manifest with dependencies passes the
				// reader and stops at the dependency check of the registry. A manifest that requires a plugin category stops at
				// the category check of the install, because the index holds no plugin of that category.
				requiresCategory := "sok: plugin probe requires a terminal plugin, and no installed and enabled plugin is one\n"
				if !(code == 0 && installed) && !(code == 1 && strings.HasPrefix(stderr, "sok: probe 0.2.0: dependency ") && !installed) &&
					!(code == 1 && stderr == requiresCategory && !installed) {
					t.Fatalf("install refused an accepted manifest: code %d stderr %q", code, stderr)
				}
				return
			}
			// Install parses plugin.json before the reader runs and refuses a value that is not an object with its
			// location; the reader text of that case names plugin.json itself.
			want := "sok: plugin probe 0.2.0 package: plugin.json: " + c.Error + "\n"
			var manifest map[string]any
			if json.Unmarshal(c.Manifest, &manifest) != nil {
				want = "sok: plugin probe 0.2.0 package: plugin.json: expected an object\n"
			}
			if code != 1 || stderr != want || installed {
				t.Fatalf("code %d stderr %q, want %q", code, stderr, want)
			}
		})
	}
}
