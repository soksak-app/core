package support

// The plugin registry of the checks: a tree of files, a sidecar release, a registry of plugin versions that the command
// registry build builds, and the run of a command of sok in the test process.

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// Run runs the command args of sok in the test process and returns its exit status, standard output and standard error.
func Run(args ...string) (int, string, string) {
	var stdout, stderr bytes.Buffer
	code := sok.Run(args, &stdout, &stderr, sok.Options{Identifier: "com.soksak.test", CoreVersion: "0.0.2"})
	return code, stdout.String(), stderr.String()
}

// WriteTree writes the content of each path. A name that ends with * gets the executable bit.
func WriteTree(t *testing.T, dir string, files map[string]string) {
	t.Helper()
	for name, content := range files {
		mode := os.FileMode(0o644)
		if strings.HasSuffix(name, "*") {
			name, mode = strings.TrimSuffix(name, "*"), 0o755
		}
		path := filepath.Join(dir, filepath.FromSlash(name))
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(content), mode); err != nil {
			t.Fatal(err)
		}
	}
}

// SidecarTree writes the package of the sidecar worker of version version with its executable and returns its folder.
func SidecarTree(t *testing.T, version string) string {
	dir := t.TempDir()
	WriteTree(t, dir, map[string]string{
		"package.json":                       `{"name": "@scope/sidecar-worker", "version": "` + version + `", "files": ["sidecar.json", "` + ExecutablePath("build/worker") + `"]}`,
		"sidecar.json":                       `{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe"}`,
		ExecutablePath("build/worker") + "*": "binary " + version,
		"build/intermediate":                 "not listed",
	})
	return dir
}

// PluginVersionsFor builds a registry in which the plugin requires core version core.
func PluginVersionsFor(t *testing.T, core string, versions ...string) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	releases := t.TempDir()
	var entries []string
	for _, version := range versions {
		dir := t.TempDir()
		WriteTree(t, dir, map[string]string{
			"package.json": `{"name": "@scope/plugin-probe", "version": "` + version + `", "engines": {"soksak": "^` + core + `"},
				"files": ["plugin.json", "ui"]}`,
			"plugin.json": `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`,
			"ui/b.js":     "b " + version,
		})
		result := PackRelease(t, dir, releases)
		entries = append(entries, `{"version": "`+version+`", "release": {"url": "`+FileURL(result["release"])+`", "sha256": "`+result["sha256"]+`"},
			"engines": {"soksak": "^`+core+`"}, "sidecars": {"@scope/sidecar-worker": "^0.1.0"}}`)
	}
	sidecar := PackRelease(t, SidecarTree(t, "0.1.0"), releases)
	registry := t.TempDir()
	ServeGitHubReleases(t, registry)
	WriteTree(t, registry, map[string]string{
		"plugins/probe.json": `{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
			"license": "MIT", "repository": "https://github.com/soksak-app/probe", "versions": [` + strings.Join(entries, ",") + `]}`,
		"sidecars/scope-sidecar-worker.json": `{"name": "@scope/sidecar-worker", "repository": "https://github.com/soksak-app/worker",
			"versions": [{"version": "0.1.0", "protocol": 1, "releases": {"` + platform + `":
			{"url": "` + FileURL(sidecar["release"]) + `", "sha256": "` + sidecar["sha256"] + `"}}}]}`,
		"revoked.json": `{"plugins": [], "sidecars": []}`,
	})
	RunJSON(t, "registry", "build", registry)
	return filepath.Join(registry, "index.json")
}

// RunJSON runs the command args of sok in the test process, fails the test unless it exits 0, and returns each member of the JSON
// object of its standard output as text.
func RunJSON(t *testing.T, args ...string) map[string]string {
	t.Helper()
	code, stdout, stderr := Run(args...)
	if code != 0 {
		t.Fatalf("%v: code %d stderr %q", args, code, stderr)
	}
	var value map[string]any
	if err := json.Unmarshal([]byte(stdout), &value); err != nil {
		t.Fatalf("%v: %v", args, err)
	}
	result := map[string]string{}
	for key, item := range value {
		result[key] = fmt.Sprint(item)
	}
	return result
}
