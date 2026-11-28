package tests

// Checks the fields of the registry index that registry build writes from each plugin.json (docs/spec/cli.md).

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// registryWithPluginJSON writes a registry folder whose release of the plugin probe carries plugin as its plugin.json, and whose
// sidecar release is the one of registryTree.
func registryWithPluginJSON(t *testing.T, plugin string) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	pluginDir := t.TempDir()
	writeTree(t, pluginDir, map[string]string{
		"package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json", "ui"]}`,
		"plugin.json":  plugin,
		"ui/b.js":      "b",
	})
	releases := t.TempDir()
	results := map[string]map[string]string{"plugin": support.PackRelease(t, pluginDir, releases)}
	results["sidecar"] = support.PackRelease(t, sidecarTree(t, "0.1.0"), releases)
	dir := t.TempDir()
	writeTree(t, dir, map[string]string{
		"plugins/probe.json": `{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
			"license": "MIT", "repository": "https://github.com/soksak-app/probe", "versions": [{"version": "0.2.0",
			"release": {"url": "file://` + results["plugin"]["release"] + `", "sha256": "` + results["plugin"]["sha256"] + `"},
			"engines": {"soksak": "^0.0.2"}, "sidecars": {"@scope/sidecar-worker": "^0.1.0"}}]}`,
		"sidecars/scope-sidecar-worker.json": `{"name": "@scope/sidecar-worker", "repository": "https://github.com/soksak-app/worker",
			"versions": [{"version": "0.1.0", "protocol": 1, "releases": {"` + platform + `":
			{"url": "file://` + results["sidecar"]["release"] + `", "sha256": "` + results["sidecar"]["sha256"] + `"}}}]}`,
		"packs/starter.json": `{"name": "starter", "description": "처음 설치하는 plugin.", "plugins": ["probe"]}`,
		"revoked.json":       `{"plugins": [], "sidecars": []}`,
	})
	support.ServeGitHubReleases(t, dir)
	return dir
}

// contract: cli.registry.index-fields
func TestRegistryBuildRefusesAPluginWithoutAMakerAndWritesNoIndex(t *testing.T) {
	dir := registryWithPluginJSON(t, `{"id": "probe", "name": "Probe", "description": "Sample.", "contributes": {}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`)
	code, _, stderr := run("registry", "build", dir)
	if code == 0 {
		t.Fatal("registry build accepted a plugin without a maker")
	}
	if want := "plugin.json maker is required"; !strings.Contains(stderr, want) {
		t.Fatalf("stderr %q, want it to name %q", stderr, want)
	}
	if _, err := os.Stat(filepath.Join(dir, "index.json")); !os.IsNotExist(err) {
		t.Fatalf("index.json exists after the refusal: %v", err)
	}
}

// contract: cli.registry.index-fields
func TestRegistryBuildCopiesTheCategoriesOfThePluginJSONIntoTheEntry(t *testing.T) {
	dir := registryWithPluginJSON(t, `{"id": "probe", "maker": "soksak", "categories": ["terminal"], "name": "Probe", "description": "Sample.", "contributes": {}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`)
	code, _, stderr := run("registry", "build", dir)
	if code != 0 {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	raw, err := os.ReadFile(filepath.Join(dir, "index.json"))
	if err != nil {
		t.Fatal(err)
	}
	var index struct {
		Plugins []struct {
			Maker      string   `json:"maker"`
			Categories []string `json:"categories"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal(raw, &index); err != nil {
		t.Fatal(err)
	}
	if len(index.Plugins) != 1 {
		t.Fatalf("index holds %d plugins, want 1", len(index.Plugins))
	}
	if got := index.Plugins[0].Categories; len(got) != 1 || got[0] != "terminal" {
		t.Fatalf("categories %q, want [terminal]", got)
	}
	if index.Plugins[0].Maker != "soksak" {
		t.Fatalf("maker %q, want soksak", index.Plugins[0].Maker)
	}
}

// contract: cli.registry.index-fields
func TestRegistryBuildKeepsTheUpdatedDateOfAListedVersionWhoseReleaseIsGone(t *testing.T) {
	dir := registryWithPluginJSON(t, `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`)
	if code, _, stderr := run("registry", "build", dir); code != 0 {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	index := filepath.Join(dir, "index.json")
	raw, err := os.ReadFile(index)
	if err != nil {
		t.Fatal(err)
	}
	var document map[string]any
	if err := json.Unmarshal(raw, &document); err != nil {
		t.Fatal(err)
	}
	document["plugins"].([]any)[0].(map[string]any)["updated"] = "2026-01-02"
	previous, err := json.Marshal(document)
	if err != nil {
		t.Fatal(err)
	}
	previousPath := filepath.Join(t.TempDir(), "previous.json")
	if err := os.WriteFile(previousPath, previous, 0o644); err != nil {
		t.Fatal(err)
	}
	// The previous index lists the version 0.2.0 of probe. Its release is removed from the registry, so the build carries the version
	// and keeps the date of the previous index.
	release := releaseOfProbe(t, filepath.Join(dir, "plugins", "probe.json"))
	if err := os.Remove(release); err != nil {
		t.Fatal(err)
	}
	if code, _, stderr := run("registry", "build", dir, "--previous", "file://"+previousPath); code != 0 {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	raw, err = os.ReadFile(index)
	if err != nil {
		t.Fatal(err)
	}
	var built struct {
		Plugins []struct {
			Updated string `json:"updated"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal(raw, &built); err != nil {
		t.Fatal(err)
	}
	if len(built.Plugins) != 1 || built.Plugins[0].Updated != "2026-01-02" {
		t.Fatalf("index entries %+v, want the updated date 2026-01-02 kept", built.Plugins)
	}
}

// releaseOfProbe returns the path of the release file of version 0.2.0 that the registry entry of probe names.
func releaseOfProbe(t *testing.T, entry string) string {
	t.Helper()
	raw, err := os.ReadFile(entry)
	if err != nil {
		t.Fatal(err)
	}
	var document struct {
		Versions []struct {
			Release struct {
				URL string `json:"url"`
			} `json:"release"`
		} `json:"versions"`
	}
	if err := json.Unmarshal(raw, &document); err != nil {
		t.Fatal(err)
	}
	const prefix = "file://"
	url := document.Versions[0].Release.URL
	if len(url) <= len(prefix) || url[:len(prefix)] != prefix {
		t.Fatalf("release %q is not a file address", url)
	}
	return url[len(prefix):]
}
