package tests

// Checks that a plugin installation verifies and extracts the release and replaces installed.json in one step
// (docs/spec/cli.md).

import (
	"encoding/json"
	"fmt"
	"github.com/soksak-app/core/packages/sok/go/src"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
	"github.com/soksak-app/core/packages/sok/go/tests/support"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"regexp"
	"slices"
	"strings"
	"testing"
)

// writeTree writes the content of each path. A name that ends with * gets the executable bit.
func writeTree(t *testing.T, dir string, files map[string]string) {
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

func pluginTree(t *testing.T) string {
	dir := t.TempDir()
	writeTree(t, dir, map[string]string{
		"package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"},
			"files": ["plugin.json", "ui"]}`,
		"plugin.json":   `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`,
		"ui/b.js":       "b",
		"ui/a/run.sh*":  "run",
		"test/skip.mjs": "not listed",
	})
	return dir
}

func sidecarTree(t *testing.T, version string) string {
	dir := t.TempDir()
	writeTree(t, dir, map[string]string{
		"package.json": `{"name": "@scope/sidecar-worker", "version": "` + version + `", "files": ["sidecar.json", "` + support.ExecutablePath("build/worker") + `"]}`,
		"sidecar.json": `{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe"}`,
		support.ExecutablePath("build/worker") + "*": "binary " + version,
		"build/intermediate":                         "not listed",
	})
	return dir
}

// pluginVersions builds a registry from one packed release for each version of the plugin probe and a release of
// sidecar 0.1.0, and returns the path of index.json after the build.
func pluginVersions(t *testing.T, versions ...string) string {
	t.Helper()
	return pluginVersionsFor(t, "0.0.2", versions...)
}

// pluginVersionsFor builds a registry in which the plugin requires core version core.
func pluginVersionsFor(t *testing.T, core string, versions ...string) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	releases := t.TempDir()
	var entries []string
	for _, version := range versions {
		dir := t.TempDir()
		writeTree(t, dir, map[string]string{
			"package.json": `{"name": "@scope/plugin-probe", "version": "` + version + `", "engines": {"soksak": "^` + core + `"},
				"files": ["plugin.json", "ui"]}`,
			"plugin.json": `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}, "dependencies": {"@scope/sidecar-worker": "^0.1.0"}}`,
			"ui/b.js":     "b " + version,
		})
		result := support.PackRelease(t, dir, releases)
		entries = append(entries, `{"version": "`+version+`", "release": {"url": "`+support.FileURL(result["release"])+`", "sha256": "`+result["sha256"]+`"},
			"engines": {"soksak": "^`+core+`"}, "sidecars": {"@scope/sidecar-worker": "^0.1.0"}}`)
	}
	sidecar := support.PackRelease(t, sidecarTree(t, "0.1.0"), releases)
	registry := t.TempDir()
	support.ServeGitHubReleases(t, registry)
	writeTree(t, registry, map[string]string{
		"plugins/probe.json": `{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
			"license": "MIT", "repository": "https://github.com/soksak-app/probe", "versions": [` + strings.Join(entries, ",") + `]}`,
		"sidecars/scope-sidecar-worker.json": `{"name": "@scope/sidecar-worker", "repository": "https://github.com/soksak-app/worker",
			"versions": [{"version": "0.1.0", "protocol": 1, "releases": {"` + platform + `":
			{"url": "` + support.FileURL(sidecar["release"]) + `", "sha256": "` + sidecar["sha256"] + `"}}}]}`,
		"revoked.json": `{"plugins": [], "sidecars": []}`,
	})
	runJSON(t, "registry", "build", registry)
	return filepath.Join(registry, "index.json")
}

func runJSON(t *testing.T, args ...string) map[string]string {
	t.Helper()
	code, stdout, stderr := run(args...)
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

func readText(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func exists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}

// contract: cli.plugin.install-extracts-and-records
func TestPluginInstallExtractsCheckedReleasesAndRecordsTheState(t *testing.T) {
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	index := pluginVersionsFor(t, "0.0.2", "0.2.0")
	config := t.TempDir()
	if result := runJSON(t, "registry", "use", index, "--config-dir", config); result["index"] != support.FileURL(index) {
		t.Fatalf("registry use %v", result)
	}
	if text := readText(t, filepath.Join(config, "plugins/registry.json")); text != `{"format":1,"index":"`+support.FileURL(index)+`"}`+"\n" {
		t.Fatalf("registry.json %q", text)
	}
	code, stdout, stderr := run("plugin", "install", "probe", "--config-dir", config)
	want := `{
  "plugin": {
    "version": "0.2.0",
    "path": "plugins/probe/0.2.0",
    "enabled": true,
    "sidecars": {
      "@scope/sidecar-worker": "^0.1.0"
    }
  },
  "sidecars": {
    "@scope/sidecar-worker": "0.1.0"
  }
}
`
	if code != 0 || stdout != want {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
	if text := readText(t, filepath.Join(config, "plugins/probe/0.2.0/ui/b.js")); text != "b 0.2.0" {
		t.Fatalf("ui/b.js %q", text)
	}
	// Windows keeps no Unix mode, so there the file is checked without it.
	worker := filepath.Join(config, "sidecars/scope-sidecar-worker/0.1.0", platform, filepath.FromSlash(support.ExecutablePath("build/worker")))
	if info, err := os.Stat(worker); err != nil || (support.UnixModes() == nil && info.Mode().Perm() != 0o755) {
		t.Fatalf("worker %v %v", info, err)
	}
	installed := readText(t, filepath.Join(config, "plugins/installed.json"))
	sidecarPath := `"path": "sidecars/scope-sidecar-worker/0.1.0/` + platform + `"`
	if !strings.Contains(installed, sidecarPath) || !strings.Contains(installed, `"version": "0.2.0"`) {
		t.Fatalf("installed.json %s", installed)
	}
	// Installing the same version again changes nothing.
	if code, again, _ := run("plugin", "install", "probe", "--config-dir", config); code != 0 || again != stdout {
		t.Fatalf("repeat %d %q", code, again)
	}
	if text := readText(t, filepath.Join(config, "plugins/installed.json")); text != installed {
		t.Fatalf("repeat changed installed.json %s", text)
	}
}

// unsafeRelease writes a release that holds a path outside the folder next to package.json and plugin.json, and returns
// its sha256.
func unsafeRelease(t *testing.T, path string) string {
	t.Helper()
	return support.WriteRelease(t, path, []support.ReleaseEntry{
		{Name: "package/package.json", Content: `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}`, Mode: 0o644},
		{Name: "package/plugin.json", Content: `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}`, Mode: 0o644},
		{Name: "../escape.txt", Content: "outside", Mode: 0o644},
	})
}

// contract: cli.plugin.install-failure-keeps-state
func TestPluginInstallFailureKeepsThePreviousState(t *testing.T) {
	config := t.TempDir()
	code, _, stderr := run("plugin", "install", "probe", "--config-dir", config)
	if code != 1 || stderr != "sok: "+filepath.Join(config, "plugins/registry.json")+" does not exist; run sok registry use <index.json>\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	// When the release changes after index was written, the hash comparison stops the installation.
	index := pluginVersions(t, "0.2.0")
	runJSON(t, "registry", "use", index, "--config-dir", config)
	var registry map[string]any
	if err := json.Unmarshal([]byte(readText(t, index)), &registry); err != nil {
		t.Fatal(err)
	}
	url := registry["plugins"].([]any)[0].(map[string]any)["versions"].([]any)[0].(map[string]any)["release"].(map[string]any)["url"].(string)
	release, err := sok.FilePath(url)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(release, []byte("changed"), 0o644); err != nil {
		t.Fatal(err)
	}
	code, _, stderr = run("plugin", "install", "probe", "--config-dir", config)
	if code != 1 || !strings.HasPrefix(stderr, "sok: plugin probe 0.2.0 package: "+release+" has sha256 ") {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) || exists(filepath.Join(config, "plugins/probe/0.2.0")) {
		t.Fatal("a failed install changed the installation")
	}
	// A release that holds a path outside the folder is not extracted.
	sum := unsafeRelease(t, release)
	registryDir := filepath.Dir(index)
	replaceIn(t, filepath.Join(registryDir, "plugins/probe.json"), `"sidecars": {"@scope/sidecar-worker": "^0.1.0"}}]`, `"sidecars": {}}]`, 1)
	text := readText(t, filepath.Join(registryDir, "plugins/probe.json"))
	old := strings.Split(strings.Split(text, `"sha256": "`)[1], `"`)[0]
	replaceIn(t, filepath.Join(registryDir, "plugins/probe.json"), old, sum, 1)
	runJSON(t, "registry", "build", registryDir)
	code, _, stderr = run("plugin", "install", "probe", "--config-dir", config)
	if code != 1 || stderr != "sok: plugin probe 0.2.0 package: release entry ../escape.txt leaves the folder\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) || exists(filepath.Join(config, "plugins/probe/0.2.0")) ||
		exists(filepath.Join(config, "plugins/probe/escape.txt")) {
		t.Fatal("an unsafe release changed the installation")
	}
}

// installRelease points the probe 0.2.0 entry of the registry at a release of entries, without sidecars, rebuilds the
// index and installs probe in a new configuration; it returns the configuration, the exit status and stderr.
func installRelease(t *testing.T, entries []support.ReleaseEntry) (string, int, string) {
	t.Helper()
	registryDir := filepath.Dir(pluginVersions(t, "0.2.0"))
	release := filepath.Join(registryDir, "custom.tgz")
	sum := support.WriteRelease(t, release, entries)
	entry := filepath.Join(registryDir, "plugins/probe.json")
	replaceIn(t, entry, `"sidecars": {"@scope/sidecar-worker": "^0.1.0"}}]`, `"sidecars": {}}]`, 1)
	text := readText(t, entry)
	url := strings.Split(strings.Split(text, `"url": "`)[1], `"`)[0]
	replaceIn(t, entry, url, support.FileURL(release), 1)
	old := strings.Split(strings.Split(text, `"sha256": "`)[1], `"`)[0]
	replaceIn(t, entry, old, sum, 1)
	runJSON(t, "registry", "build", registryDir)
	config := t.TempDir()
	runJSON(t, "registry", "use", filepath.Join(registryDir, "index.json"), "--config-dir", config)
	code, _, stderr := run("plugin", "install", "probe", "--config-dir", config)
	return config, code, stderr
}

// probeEntries are the release entries of probe 0.2.0 with manifest as plugin.json and the extra files.
func probeEntries(manifest string, extra ...support.ReleaseEntry) []support.ReleaseEntry {
	return append([]support.ReleaseEntry{
		{Name: "package/package.json", Content: `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json", "ui"]}`, Mode: 0o644},
		{Name: "package/plugin.json", Content: manifest, Mode: 0o644},
	}, extra...)
}

const probeManifest = `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}`
const viewManifest = `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "mark": "P", "icon": "<svg></svg>", "surface": {"composition": {"kind": "view", "page": "ui/page.html"}}}`

// contract: cli.plugin.install-refuses-entry-outside-package
// A plugin release is the pnpm pack file (docs/spec/installation.md#plugin-release), so an entry that does not start
// with package/ is refused and nothing is installed (F355-2).
func TestPluginInstallRefusesAReleaseEntryOutsidePackage(t *testing.T) {
	config, code, stderr := installRelease(t, probeEntries(probeManifest, support.ReleaseEntry{Name: "stray.txt", Content: "outside", Mode: 0o644}))
	if code != 1 || stderr != "sok: plugin probe 0.2.0 package: entry stray.txt is outside package/\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) || exists(filepath.Join(config, "plugins/probe/0.2.0")) {
		t.Fatal("a refused release changed the installation")
	}
}

// contract: cli.plugin.install-requires-loaded-modules
// The surface module, the view page, the dialog pages, the service page and the tab overlay pages that plugin.json loads are files of the release,
// so a release without one is refused before anything is installed (F355-2, F1129-1, F1831-1, F1844-1).
func TestPluginInstallRefusesAReleaseWithoutTheViewPage(t *testing.T) {
	config, code, stderr := installRelease(t, probeEntries(viewManifest, support.ReleaseEntry{Name: "package/ui/b.js", Content: "b", Mode: 0o644}))
	if code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin.json: view page ui/page.html is not in the release\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) {
		t.Fatal("a refused release changed the installation")
	}
	if _, code, stderr := installRelease(t, probeEntries(viewManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644})); code != 0 || stderr != "" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	dialogManifest := strings.Replace(viewManifest, `"surface":`, `"dialogs": {"edit": {"page": "ui/edit.html"}}, "surface":`, 1)
	if _, code, stderr := installRelease(t, probeEntries(dialogManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644})); code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin.json: dialog page ui/edit.html is not in the release\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if _, code, stderr := installRelease(t, probeEntries(dialogManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644}, support.ReleaseEntry{Name: "package/ui/edit.html", Content: "<!doctype html>", Mode: 0o644})); code != 0 || stderr != "" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	// The service page is a page of the plugin like a dialog page (docs/spec/plugins.md#services).
	serviceManifest := `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "service": {"page": "ui/service.html"}}`
	if _, code, stderr := installRelease(t, probeEntries(serviceManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644})); code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin.json: service page ui/service.html is not in the release\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if _, code, stderr := installRelease(t, probeEntries(serviceManifest, support.ReleaseEntry{Name: "package/ui/service.html", Content: "<!doctype html>", Mode: 0o644})); code != 0 || stderr != "" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	// The page of a tab overlay is a page of the plugin like a dialog page (docs/spec/plugins.md#tab-overlays).
	overlayManifest := `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "ui/gui.html"}}]}`
	if _, code, stderr := installRelease(t, probeEntries(overlayManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644})); code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin.json: tab overlay page ui/gui.html is not in the release\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if _, code, stderr := installRelease(t, probeEntries(overlayManifest, support.ReleaseEntry{Name: "package/ui/gui.html", Content: "<!doctype html>", Mode: 0o644})); code != 0 || stderr != "" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	// The settings view is removed: a plugin declares its settings, which the settings tab draws (docs/spec/settings.md#controls).
	settingsManifest := strings.Replace(viewManifest, `"surface":`, `"settingsView": {"page": "ui/settings.html"}, "surface":`, 1)
	if _, code, stderr := installRelease(t, probeEntries(settingsManifest, support.ReleaseEntry{Name: "package/ui/page.html", Content: "<!doctype html>", Mode: 0o644})); code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin.json: plugin probe: settingsView is removed; a plugin declares its settings\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
}

// contract: cli.plugin.install-requires-sidecar-executable
// A sidecar release is the npm pack file of the sidecar folder (docs/spec/installation.md#sidecar-release), so the
// installer refuses a release that does not hold the executable that its sidecar.json names (F355-5).
func TestPluginInstallRefusesASidecarReleaseWithoutItsExecutable(t *testing.T) {
	platform := mustPlatform(t)
	registryDir := filepath.Dir(pluginVersions(t, "0.2.0"))
	release := filepath.Join(registryDir, "sidecar.tgz")
	sum := support.WriteRelease(t, release, []support.ReleaseEntry{
		{Name: "package/package.json", Content: `{"name": "@scope/sidecar-worker", "version": "0.1.0", "files": ["sidecar.json", "build/worker"]}`, Mode: 0o644},
		{Name: "package/sidecar.json", Content: `{"executable": "build/worker", "displayName": "soksak://sidecar/probe", "protocol": 1}`, Mode: 0o644},
	})
	entry := filepath.Join(registryDir, "sidecars/scope-sidecar-worker.json")
	text := readText(t, entry)
	replaceIn(t, entry, strings.Split(strings.Split(text, `"url": "`)[1], `"`)[0], support.FileURL(release), 1)
	replaceIn(t, entry, strings.Split(strings.Split(text, `"sha256": "`)[1], `"`)[0], sum, 1)
	runJSON(t, "registry", "build", registryDir)
	config := t.TempDir()
	runJSON(t, "registry", "use", filepath.Join(registryDir, "index.json"), "--config-dir", config)
	code, _, stderr := run("plugin", "install", "probe", "--config-dir", config)
	want := "sok: sidecar @scope/sidecar-worker 0.1.0 " + platform + ": sidecar.json: executable " + support.ExecutablePath("build/worker") + " is not in the release\n"
	if code != 1 || stderr != want {
		t.Fatalf("code %d stderr %q, want %q", code, stderr, want)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) {
		t.Fatal("a refused sidecar release changed the installation")
	}
}

// contract: cli.plugin.install-refuses-binary-path
// The .binary path segment is reserved for the binary store of a page, so a release that holds a file under it is
// refused (F355-2).
func TestPluginInstallRefusesAReleaseWithABinaryPath(t *testing.T) {
	config, code, stderr := installRelease(t, probeEntries(probeManifest, support.ReleaseEntry{Name: "package/ui/.binary/x", Content: "x", Mode: 0o644}))
	if code != 1 || stderr != "sok: plugin probe 0.2.0 package: plugin release holds ui/.binary/x: the .binary path is reserved for the binary store\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	if exists(filepath.Join(config, "plugins/installed.json")) {
		t.Fatal("a refused release changed the installation")
	}
}

// contract: cli.plugin.update-remove-enable-list
func TestPluginUpdateKeepsOnlyTheVersionInUseAndRemoveDeletesTheFolders(t *testing.T) {
	config := t.TempDir()
	runJSON(t, "registry", "use", pluginVersions(t, "0.2.0"), "--config-dir", config)
	code, _, stderr := run("plugin", "update", "probe", "--config-dir", config)
	if code != 1 || stderr != "sok: plugin probe is not installed\n" {
		t.Fatalf("code %d stderr %q", code, stderr)
	}
	run("plugin", "install", "probe", "--config-dir", config)
	code, stdout, _ := run("plugin", "disable", "probe", "--config-dir", config)
	if code != 0 || !strings.Contains(stdout, `"enabled": false`) {
		t.Fatalf("disable %d %q", code, stdout)
	}
	for _, version := range []string{"0.3.0", "0.4.0"} {
		runJSON(t, "registry", "use", pluginVersions(t, "0.2.0", version), "--config-dir", config)
		code, stdout, stderr := run("plugin", "update", "probe", "--config-dir", config)
		if code != 0 || !strings.Contains(stdout, `"version": "`+version+`"`) || strings.Contains(stdout, `"previous"`) ||
			!strings.Contains(stdout, `"enabled": false`) {
			t.Fatalf("update to %s: %d %q %q", version, code, stdout, stderr)
		}
	}
	entries, err := os.ReadDir(filepath.Join(config, "plugins/probe"))
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, entry := range entries {
		names = append(names, entry.Name())
	}
	if fmt.Sprint(names) != "[0.4.0]" {
		t.Fatalf("version folders %v", names)
	}
	code, stdout, _ = run("plugin", "list", "--config-dir", config)
	if code != 0 || !strings.Contains(stdout, `"probe": {`) || !strings.Contains(stdout, `"format": 3`) {
		t.Fatalf("list %d %q", code, stdout)
	}
	code, stdout, _ = run("plugin", "enable", "probe", "--config-dir", config)
	if code != 0 || !strings.Contains(stdout, `"enabled": true`) {
		t.Fatalf("enable %d %q", code, stdout)
	}
	code, stdout, _ = run("plugin", "remove", "probe", "--config-dir", config)
	if code != 0 || stdout != "null\n" {
		t.Fatalf("remove %d %q", code, stdout)
	}
	if exists(filepath.Join(config, "plugins/probe")) || exists(filepath.Join(config, "sidecars/scope-sidecar-worker")) {
		t.Fatal("remove left plugin or sidecar folders")
	}
	if text := readText(t, filepath.Join(config, "plugins/installed.json")); text != "{\n  \"format\": 3,\n  \"plugins\": {},\n  \"sidecars\": {}\n}\n" {
		t.Fatalf("installed.json %q", text)
	}
	code, _, stderr = run("plugin", "remove", "probe", "--config-dir", config)
	if code != 1 || stderr != "sok: plugin probe is not installed\n" {
		t.Fatalf("second remove %d %q", code, stderr)
	}
}

// stateJSON turns the result of ReadPluginsState into a JSON text.
func stateJSON(t *testing.T, config string) string {
	t.Helper()
	state, err := sok.ReadPluginsState(config, sok.CoreVersion)
	if err != nil {
		t.Fatal(err)
	}
	data, err := json.Marshal(state)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// contract: cli.plugin.state-reads-registry-and-installed
func TestPluginsStateReportsTheRegistryAndTheInstallation(t *testing.T) {
	config := t.TempDir()
	if text := stateJSON(t, config); text != `{"core":"`+sok.CoreVersion+`","registry":null,"index":null,"installed":{"format":3,"plugins":{},"sidecars":{}},"folders":0,"firstRun":true,"starter":null,"held":[]}` {
		t.Fatalf("state without a registry = %s", text)
	}
	index := pluginVersions(t, "0.2.0")
	runJSON(t, "registry", "use", index, "--config-dir", config)
	if _, err := sok.RunPluginAction(config, "install", "probe", "0.0.2", mustPlatform(t), sok.Running{}); err != nil {
		t.Fatal(err)
	}
	state, err := sok.ReadPluginsState(config, sok.CoreVersion)
	if err != nil {
		t.Fatal(err)
	}
	if state.Registry == nil || *state.Registry != support.FileURL(index) {
		t.Fatalf("registry = %v", state.Registry)
	}
	if checked, ok := state.Index.(*sok.Index); !ok || len(checked.Plugins) != 1 || checked.Plugins[0].ID != "probe" {
		t.Fatalf("index = %#v", state.Index)
	}
	if plugin := state.Installed.Plugins["probe"]; plugin.Version != "0.2.0" || !plugin.Enabled {
		t.Fatalf("installed = %#v", state.Installed)
	}
	if state.FirstRun {
		t.Fatal("the state after an install reports a first run")
	}
	// An index that cannot be read holds its error in the index field, and the installation state is reported unchanged.
	if err := os.Remove(index); err != nil {
		t.Fatal(err)
	}
	_, missing := os.Stat(index)
	if text := stateJSON(t, config); !strings.Contains(text, `"index":{"error":`+jsonText(t, index+": "+sokplatform.Reason(missing))+`}`) || !strings.Contains(text, `"probe":{`) {
		t.Fatalf("state with a missing index = %s", text)
	}
	if err := os.WriteFile(filepath.Join(config, "plugins/installed.json"), []byte("{"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.ReadPluginsState(config, sok.CoreVersion); err == nil || !strings.Contains(err.Error(), "installed.json is not valid JSON") {
		t.Fatalf("state with an invalid installed.json: %v", err)
	}
}

// contract: cli.plugin.state-reads-and-rejects-starter-job
func TestPluginsStateReadsAndRejectsInvalidStarterJob(t *testing.T) {
	config := t.TempDir()
	path := filepath.Join(config, "plugins", "starter.json")
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	job := `{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","beta"]}`
	if err := os.WriteFile(path, []byte(job), 0o644); err != nil {
		t.Fatal(err)
	}
	want := `{"core":"` + sok.CoreVersion + `","registry":null,"index":null,"installed":{"format":3,"plugins":{},"sidecars":{}},"folders":0,"firstRun":true,"starter":{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","beta"]},"held":[]}`
	if got := stateJSON(t, config); got != want {
		t.Fatalf("state with a pending starter job = %s, want %s", got, want)
	}
	for _, invalid := range []string{
		`{"format":2,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha"]}`,
		`{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha","alpha"]}`,
		`{"format":1,"state":"pending","pack":"starter","registry":"file:///registry/index.json","plugins":["alpha"],"extra":true}`,
		`{"format":1,"state":"pending","pack":"starter","registry":"sok://registry","plugins":["alpha"]}`,
	} {
		if err := os.WriteFile(path, []byte(invalid), 0o644); err != nil {
			t.Fatal(err)
		}
		if _, err := sok.ReadPluginsState(config, sok.CoreVersion); err == nil || !strings.Contains(err.Error(), filepath.Join(config, "plugins/starter.json")) {
			t.Fatalf("state with invalid starter job %s: %v", invalid, err)
		}
	}
}

// contract: cli.plugin.starter-job-transitions-are-bound-to-snapshot
func TestStarterJobTransitionsAreDurableAndBoundToTheSnapshot(t *testing.T) {
	config := t.TempDir()
	index := pluginVersionsFor(t, sok.CoreVersion, "0.2.0")
	runJSON(t, "registry", "use", index, "--config-dir", config)
	request := sok.StarterJobRequest{State: "pending", Pack: "starter", Registry: support.FileURL(index), Plugins: []string{"probe"}}
	job, err := sok.WriteStarterJob(config, request)
	if err != nil {
		t.Fatal(err)
	}
	state, err := sok.ReadPluginsState(config, sok.CoreVersion)
	if err != nil || job.State != "pending" || state.Starter == nil || state.Starter.State != "pending" || state.Starter.Pack != "starter" || state.Starter.Registry != support.FileURL(index) || !reflect.DeepEqual(state.Starter.Plugins, []string{"probe"}) {
		t.Fatalf("pending starter job = %#v, state %#v, error %v", job, state, err)
	}
	path := filepath.Join(config, sok.StarterJobFile)
	before := readText(t, path)
	wrong := request
	wrong.Plugins = []string{"other"}
	if _, err := sok.WriteStarterJob(config, sok.StarterJobRequest{State: "complete", Pack: wrong.Pack, Registry: wrong.Registry, Plugins: wrong.Plugins}); err == nil {
		t.Fatal("completion accepted a different job snapshot")
	}
	if got := readText(t, path); got != before {
		t.Fatalf("mismatched completion changed starter job: %s", got)
	}
	if _, err := sok.RunPluginAction(config, "install", "probe", sok.CoreVersion, mustPlatform(t), sok.Running{}); err != nil {
		t.Fatal(err)
	}
	state, err = sok.ReadPluginsState(config, sok.CoreVersion)
	if err != nil || state.FirstRun || state.Starter == nil || state.Starter.State != "pending" {
		t.Fatalf("pending job after an earlier successful install = %#v, %v", state, err)
	}
	otherIndex := pluginVersions(t, "0.2.0")
	if _, err := sok.UseRegistry(config, support.FileURL(otherIndex), sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.WriteStarterJob(config, sok.StarterJobRequest{State: "complete", Pack: request.Pack, Registry: request.Registry, Plugins: request.Plugins}); err == nil {
		t.Fatal("completion accepted a changed current registry")
	}
	if got := readText(t, path); got != before {
		t.Fatalf("registry mismatch changed starter job: %s", got)
	}
	if _, err := sok.UseRegistry(config, request.Registry, sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.RunPluginAction(config, "disable", "probe", sok.CoreVersion, "", sok.Running{}); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.WriteStarterJob(config, sok.StarterJobRequest{State: "complete", Pack: request.Pack, Registry: request.Registry, Plugins: request.Plugins}); err != nil {
		t.Fatalf("completion rejected a present but disabled plugin: %v", err)
	}
	if state, err := sok.ReadPluginsState(config, sok.CoreVersion); err != nil || state.Starter == nil || state.Starter.State != "complete" {
		t.Fatalf("completed job after read: %#v, %v", state, err)
	}
	if _, err := sok.WriteStarterJob(config, request); err == nil {
		t.Fatal("a completed job was reset to pending")
	}
	legacy := t.TempDir()
	if _, err := sok.UseRegistry(legacy, request.Registry, sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.RunPluginAction(legacy, "install", "probe", sok.CoreVersion, mustPlatform(t), sok.Running{}); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.WriteStarterJob(legacy, request); err == nil {
		t.Fatal("an existing profile without a starter job was reclassified as a first run")
	}
	if _, err := os.Stat(filepath.Join(legacy, sok.StarterJobFile)); !os.IsNotExist(err) {
		t.Fatalf("legacy profile gained a starter job: %v", err)
	}
}

// contract: cli.plugin.action-runs-the-command
func TestRunPluginActionMatchesThePluginCommands(t *testing.T) {
	config := t.TempDir()
	runJSON(t, "registry", "use", pluginVersions(t, "0.2.0"), "--config-dir", config)
	if _, err := sok.RunPluginAction(config, "install", "probe", "0.0.2", mustPlatform(t), sok.Running{}); err != nil {
		t.Fatal(err)
	}
	disabled, err := sok.RunPluginAction(config, "disable", "probe", "0.0.2", "", sok.Running{})
	if err != nil {
		t.Fatal(err)
	}
	if plugin, ok := disabled.(sok.InstalledPlugin); !ok || plugin.Enabled {
		t.Fatalf("disable = %#v", disabled)
	}
	_, stdout, _ := run("plugin", "list", "--config-dir", config)
	if !strings.Contains(stdout, `"enabled": false`) {
		t.Fatalf("plugin list after disable %s", stdout)
	}
	if _, err := sok.RunPluginAction(config, "rename", "probe", "0.0.2", "", sok.Running{}); err == nil || err.Error() != `unknown plugin action "rename"` {
		t.Fatalf("unknown action: %v", err)
	}
	if removed, err := sok.RunPluginAction(config, "remove", "probe", "0.0.2", "", sok.Running{}); err != nil || removed != nil {
		t.Fatalf("remove = %v, %v", removed, err)
	}
	if exists(filepath.Join(config, "plugins/probe")) {
		t.Fatal("remove kept the plugin folder")
	}
}

func mustPlatform(t *testing.T) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	return platform
}

// contract: cli.file.errors-name-the-path-and-the-reason
func TestFileErrorsNameThePathAndTheReason(t *testing.T) {
	config := t.TempDir()
	missing := filepath.Join(config, "missing.json")
	_, absent := os.Stat(missing)
	if _, err := sok.UseRegistry(config, missing, sok.DefaultFetcher); err == nil || err.Error() != missing+": "+sokplatform.Reason(absent) {
		t.Fatalf("missing index error = %v", err)
	}
	installed := filepath.Join(config, "plugins", "installed.json")
	if err := os.MkdirAll(filepath.Dir(installed), 0o755); err != nil {
		t.Fatal(err)
	}
	state, err := os.ReadFile(filepath.Join("fixtures", "installed-empty.json"))
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(installed, state, 0o644); err != nil {
		t.Fatal(err)
	}
	// The reader is a process of the built sok, because the mode cannot stop a read of this process when it overrides the
	// permissions.
	reader, err := support.LockFile(installed, builtSok(t))
	if err != nil {
		t.Fatal(err)
	}
	code, stdout, stderr := runCommand(t, reader, nil, "plugin", "list", "--config-dir", config)
	if err := support.UnlockFile(installed); err != nil {
		t.Fatal(err)
	}
	denied, err := support.DeniedReadReason()
	if err != nil {
		t.Fatal(err)
	}
	if code != 1 || stdout != "" || stderr != "sok: "+installed+": "+denied+"\n" {
		t.Fatalf("unreadable installed state: status %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.plugin.install-modes-ignore-the-umask
func TestPluginInstallSetsTheModesWhateverTheUmask(t *testing.T) {
	if reason := support.UnixModes(); reason != nil {
		t.Skip(reason)
	}
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	// The built sok chooses plugins with the CoreVersion of this Go package.
	index := pluginVersionsFor(t, sok.CoreVersion, "0.2.0")
	config := t.TempDir()
	runJSON(t, "registry", "use", index, "--config-dir", config)
	// The umask belongs to the executable process, so the check builds sok and runs it in a shell with umask 077.
	binary := filepath.Join(t.TempDir(), "sok")
	if output, err := exec.Command("go", "build", "-o", binary, "github.com/soksak-app/core/packages/sok/go/src/cmd/sok").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, output)
	}
	install := exec.Command("sh", "-c", `umask 077 && exec "$0" "$@"`, binary, "plugin", "install", "probe", "--config-dir", config)
	if output, err := install.CombinedOutput(); err != nil {
		t.Fatalf("plugin install: %v\n%s", err, output)
	}
	for path, want := range map[string]os.FileMode{
		filepath.Join(config, "sidecars/scope-sidecar-worker/0.1.0", platform, "build/worker"): 0o755,
		filepath.Join(config, "plugins/probe/0.2.0/ui/b.js"):                                   0o644,
	} {
		if info, err := os.Stat(path); err != nil || info.Mode().Perm() != want {
			t.Fatalf("%s: mode %v err %v, want %v", path, info.Mode().Perm(), err, want)
		}
	}
}

// dependent is a test plugin version with plugin.json dependencies. Its package is @scope/plugin-<id>.
type dependent struct {
	id, version  string
	dependencies map[string]string
}

func jsonText(t *testing.T, value any) string {
	t.Helper()
	data, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// dependencyRegistry writes the entry files of a registry folder with a packed release of each version and the release
// of sidecar worker 0.1.0, writes index.json from the same entries without checking them, and returns the registry
// folder. The sidecars of a version hold only the dependencies that start with @scope/sidecar-, and its plugins hold
// the ones that start with @scope/plugin-. The index is written here so that a test can judge a dependency that the
// build refuses.
func dependencyRegistry(t *testing.T, versions ...dependent) string {
	t.Helper()
	platform := mustPlatform(t)
	releases := t.TempDir()
	type entry = map[string]any
	plugins := map[string]entry{}
	pluginDeps := map[string]map[string]string{}
	var ids []string
	for _, item := range versions {
		dir := t.TempDir()
		writeTree(t, dir, map[string]string{
			"package.json": `{"name": "@scope/plugin-` + item.id + `", "version": "` + item.version + `", "engines": {"soksak": "^0.0.2"},
				"files": ["plugin.json"]}`,
			"plugin.json": jsonText(t, entry{"id": item.id, "maker": "soksak", "name": "Probe", "description": "Sample.", "contributes": entry{"lib.point": []any{entry{"range": "^1.0.0", "module": "ui/b.js"}}}, "dependencies": item.dependencies}),
		})
		result := support.PackRelease(t, dir, releases)
		sidecars := map[string]string{}
		for name, rng := range item.dependencies {
			if strings.HasPrefix(name, "@scope/sidecar-") {
				sidecars[name] = rng
			}
		}
		if plugins[item.id] == nil {
			ids = append(ids, item.id)
			plugins[item.id] = entry{"id": item.id, "package": "@scope/plugin-" + item.id, "name": item.id, "description": "검사용 plugin.",
				"license": "MIT", "repository": "https://github.com/soksak-app/" + item.id, "versions": []any{}}
		}
		plugins[item.id]["versions"] = append(plugins[item.id]["versions"].([]any), entry{"version": item.version,
			"release": entry{"url": support.FileURL(result["release"]), "sha256": result["sha256"]}, "engines": entry{"soksak": "^0.0.2"}, "sidecars": sidecars})
		deps := map[string]string{}
		for name, rng := range item.dependencies {
			if strings.HasPrefix(name, "@scope/plugin-") {
				deps[name] = rng
			}
		}
		pluginDeps[item.id+" "+item.version] = deps
	}
	sidecar := support.PackRelease(t, sidecarTree(t, "0.1.0"), releases)
	worker := entry{"name": "@scope/sidecar-worker", "repository": "https://github.com/soksak-app/worker", "versions": []any{entry{"version": "0.1.0",
		"protocol": 1, "releases": entry{platform: entry{"url": support.FileURL(sidecar["release"]), "sha256": sidecar["sha256"]}}}}}
	revoked := entry{"plugins": []any{}, "sidecars": []any{}}
	files := map[string]string{"sidecars/scope-sidecar-worker.json": jsonText(t, worker), "revoked.json": jsonText(t, revoked)}
	slices.Sort(ids)
	list := []any{}
	for _, id := range ids {
		files["plugins/"+id+".json"] = jsonText(t, plugins[id])
		// An index version adds the plugins record that an entry does not hold.
		indexed := entry{}
		for key, value := range plugins[id] {
			indexed[key] = value
		}
		var versions []any
		for _, raw := range plugins[id]["versions"].([]any) {
			version := entry{}
			for key, value := range raw.(entry) {
				version[key] = value
			}
			version["plugins"] = pluginDeps[id+" "+version["version"].(string)]
			versions = append(versions, version)
		}
		indexed["versions"] = versions
		indexed["maker"] = "soksak"
		indexed["categories"] = []any{}
		indexed["updated"] = "2026-11-28"
		indexed["installs"] = 7
		list = append(list, indexed)
	}
	files["index.json"] = jsonText(t, entry{"format": 4, "plugins": list, "sidecars": []any{worker}, "packs": []any{}, "revoked": revoked})
	registry := t.TempDir()
	support.ServeGitHubReleases(t, registry)
	writeTree(t, registry, files)
	return registry
}

func base(version string) dependent {
	return dependent{"base", version, map[string]string{"@scope/sidecar-worker": "^0.1.0"}}
}

func ext(rng string) dependent {
	return dependent{"ext", "1.0.0", map[string]string{"@scope/plugin-base": rng}}
}

// useRegistry makes the configuration directory use the index.json of the registry folder.
func useRegistry(t *testing.T, config, registry string) {
	t.Helper()
	runJSON(t, "registry", "use", filepath.Join(registry, "index.json"), "--config-dir", config)
}

func installedOf(t *testing.T, config string) *sok.InstalledState {
	t.Helper()
	state, err := sok.ReadInstalled(config)
	if err != nil {
		t.Fatal(err)
	}
	return state
}

// succeeds runs a sok command and stops the test when it fails.
func succeeds(t *testing.T, args ...string) string {
	t.Helper()
	code, stdout, stderr := run(args...)
	if code != 0 {
		t.Fatalf("%v: code %d stderr %q", args, code, stderr)
	}
	return stdout
}

// contract: cli.plugin.dependencies-install
func TestPluginInstallInstallsThePluginDependencies(t *testing.T) {
	full := dependencyRegistry(t, base("1.0.0"), base("1.1.0"), base("2.0.0"), ext("^1.0.0"))
	// A provider that is not installed gets the newest version that satisfies the range.
	config := t.TempDir()
	useRegistry(t, config, full)
	stdout := succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	want := `{
  "plugin": {
    "version": "1.0.0",
    "path": "plugins/ext/1.0.0",
    "enabled": true,
    "sidecars": {}
  },
  "sidecars": {}
}
`
	if stdout != want {
		t.Fatalf("install ext %q", stdout)
	}
	state := installedOf(t, config)
	if provider := state.Plugins["base"]; provider.Version != "1.1.0" || !provider.Enabled ||
		fmt.Sprint(provider.Sidecars) != "map[@scope/sidecar-worker:^0.1.0]" || state.Sidecars["@scope/sidecar-worker"].Version != "0.1.0" {
		t.Fatalf("installed %+v", state)
	}
	if !exists(filepath.Join(config, "plugins/base/1.1.0/plugin.json")) || !exists(filepath.Join(config, "plugins/ext/1.0.0/plugin.json")) {
		t.Fatal("install ext did not extract both plugins")
	}
	// An installed provider that satisfies the range is kept and enabled.
	config = t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0")))
	succeeds(t, "plugin", "install", "base", "--config-dir", config)
	succeeds(t, "plugin", "disable", "base", "--config-dir", config)
	useRegistry(t, config, full)
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	if provider := installedOf(t, config).Plugins["base"]; provider.Version != "1.0.0" || !provider.Enabled {
		t.Fatalf("kept provider %+v", provider)
	}
	// An installed provider that does not satisfy the range gets the newest version that satisfies it.
	config = t.TempDir()
	useRegistry(t, config, full)
	succeeds(t, "plugin", "install", "base", "--config-dir", config)
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	if provider := installedOf(t, config).Plugins["base"]; provider.Version != "1.1.0" {
		t.Fatalf("replaced provider %+v", provider)
	}
}

// contract: cli.plugin.dependencies-install
func TestPluginInstallReadsAUnionInThePluginDependencies(t *testing.T) {
	// The provider gets the newest version inside one part of the union, and the installed record keeps the text of a
	// sidecar range.
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), base("1.1.0"), base("2.0.0"), base("3.0.0"),
		dependent{"ext", "1.0.0", map[string]string{"@scope/plugin-base": "1.0.0 || ^2.0.0", "@scope/sidecar-worker": "^0.3.0 || ^0.1.0"}}))
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	state := installedOf(t, config)
	if state.Plugins["base"].Version != "2.0.0" || fmt.Sprint(state.Plugins["ext"].Sidecars) != "map[@scope/sidecar-worker:^0.3.0 || ^0.1.0]" ||
		state.Sidecars["@scope/sidecar-worker"].Version != "0.1.0" {
		t.Fatalf("installed %+v", state)
	}
}

// pluginFolders lists the names in the plugins folder of the configuration directory.
func pluginFolders(t *testing.T, config string) string {
	t.Helper()
	entries, err := os.ReadDir(filepath.Join(config, "plugins"))
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, entry := range entries {
		names = append(names, entry.Name())
	}
	return strings.Join(names, " ")
}

// contract: cli.plugin.dependencies-reject
func TestPluginInstallRejectsUnresolvablePluginDependencies(t *testing.T) {
	for _, c := range []struct {
		plugin   string
		versions []dependent
		want     string
	}{
		{"ext", []dependent{{"ext", "1.0.0", map[string]string{"@scope/plugin-gone": "^1.0.0"}}},
			"sok: ext 1.0.0: dependency @scope/plugin-gone is neither a plugin nor a sidecar of the registry\n"},
		{"ext", []dependent{base("1.0.0"), ext("^2.0.0")},
			"sok: plugin base has no version for core 0.0.2 that satisfies every installed plugin: ext 1.0.0 needs ^2.0.0\n"},
		{"first", []dependent{{"first", "1.0.0", map[string]string{"@scope/plugin-second": "^1.0.0"}},
			{"second", "1.0.0", map[string]string{"@scope/plugin-first": "^1.0.0"}}},
			"sok: plugin dependency cycle: first -> second -> first\n"},
	} {
		config := t.TempDir()
		useRegistry(t, config, dependencyRegistry(t, c.versions...))
		code, _, stderr := run("plugin", "install", c.plugin, "--config-dir", config)
		if code != 1 || stderr != c.want {
			t.Fatalf("install %s: code %d stderr %q, want %q", c.plugin, code, stderr, c.want)
		}
		if folders := pluginFolders(t, config); folders != "registry.json" {
			t.Fatalf("install %s changed the installation: %s", c.plugin, folders)
		}
	}
	// A provider that the index does not list is not a plugin dependency, even when it is installed.
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0")))
	succeeds(t, "plugin", "install", "base", "--config-dir", config)
	before := readText(t, filepath.Join(config, "plugins/installed.json"))
	useRegistry(t, config, dependencyRegistry(t, ext("^1.0.0")))
	code, _, stderr := run("plugin", "install", "ext", "--config-dir", config)
	if code != 1 || stderr != "sok: ext 1.0.0: dependency @scope/plugin-base is neither a plugin nor a sidecar of the registry\n" {
		t.Fatalf("provider missing from the index: code %d stderr %q", code, stderr)
	}
	if readText(t, filepath.Join(config, "plugins/installed.json")) != before || exists(filepath.Join(config, "plugins/ext")) {
		t.Fatal("a failed install changed the installation")
	}
}

// contract: cli.plugin.dependencies-update
func TestPluginUpdateSelectsAProviderVersionThatSatisfiesEveryDependent(t *testing.T) {
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), ext("^1.0.0")))
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), base("1.1.0"), base("2.0.0"), ext("^1.0.0")))
	succeeds(t, "plugin", "update", "base", "--config-dir", config)
	if provider := installedOf(t, config).Plugins["base"]; provider.Version != "1.1.0" {
		t.Fatalf("update with a dependent %+v", provider)
	}
	// A disabled dependent also names a range.
	succeeds(t, "plugin", "disable", "ext", "--config-dir", config)
	succeeds(t, "plugin", "update", "base", "--config-dir", config)
	if provider := installedOf(t, config).Plugins["base"]; provider.Version != "1.1.0" {
		t.Fatalf("update with a disabled dependent %+v", provider)
	}
	succeeds(t, "plugin", "remove", "ext", "--config-dir", config)
	succeeds(t, "plugin", "update", "base", "--config-dir", config)
	if provider := installedOf(t, config).Plugins["base"]; provider.Version != "2.0.0" {
		t.Fatalf("update without a dependent %+v", provider)
	}
}

// contract: cli.plugin.dependencies-required
func TestPluginRemoveUsesTheManifestThatTheReaderReturned(t *testing.T) {
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), ext("^1.0.0")))
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	dependent := filepath.Join(config, "plugins/ext/1.0.0/plugin.json")
	sok.SetAfterPluginFileRead(func(file string) {
		if strings.HasSuffix(file, "ext/1.0.0/plugin.json") {
			if err := os.Remove(dependent); err != nil {
				t.Errorf("remove the dependent plugin.json: %v", err)
			}
		}
	})
	defer sok.SetAfterPluginFileRead(nil)
	_, err := sok.ChangePlugin(config, "base", "remove", sok.Running{})
	if err == nil || err.Error() != "plugin base is required by ext ^1.0.0" {
		t.Fatalf("remove base: error %v", err)
	}
}

// contract: cli.plugin.dependencies-required
func TestPluginRemoveAndDisableRefuseAPluginThatAnEnabledPluginRequires(t *testing.T) {
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), ext("^1.0.0")))
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	before := readText(t, filepath.Join(config, "plugins/installed.json"))
	for _, action := range []string{"remove", "disable"} {
		code, _, stderr := run("plugin", action, "base", "--config-dir", config)
		if code != 1 || stderr != "sok: plugin base is required by ext ^1.0.0\n" {
			t.Fatalf("%s base: code %d stderr %q", action, code, stderr)
		}
		if readText(t, filepath.Join(config, "plugins/installed.json")) != before || !exists(filepath.Join(config, "plugins/base/1.0.0/plugin.json")) {
			t.Fatalf("a refused %s changed the installation", action)
		}
	}
	// A disabled plugin does not require its provider.
	succeeds(t, "plugin", "disable", "ext", "--config-dir", config)
	succeeds(t, "plugin", "disable", "base", "--config-dir", config)
	if stdout := succeeds(t, "plugin", "remove", "base", "--config-dir", config); stdout != "null\n" {
		t.Fatalf("remove base %q", stdout)
	}
}

// contract: cli.plugin.installed-reads-name-from-package-json
func TestPluginDependentsReadTheNameFromThePackageJSONOfTheInstalledPlugin(t *testing.T) {
	config := t.TempDir()
	useRegistry(t, config, dependencyRegistry(t, base("1.0.0"), ext("^1.0.0")))
	succeeds(t, "plugin", "install", "ext", "--config-dir", config)
	if text := readText(t, filepath.Join(config, "plugins/installed.json")); strings.Contains(text, `"package"`) {
		t.Fatalf("installed.json holds package: %s", text)
	}
	file := filepath.Join(config, "plugins/base/1.0.0/package.json")
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	renamed := strings.Replace(string(data), "@scope/plugin-base", "@scope/plugin-renamed", 1)
	if renamed == string(data) {
		t.Fatalf("package.json does not name the plugin: %s", data)
	}
	if err := os.WriteFile(file, []byte(renamed), 0o644); err != nil {
		t.Fatal(err)
	}
	succeeds(t, "plugin", "disable", "base", "--config-dir", config)
	if installedOf(t, config).Plugins["base"].Enabled {
		t.Fatal("base is still enabled")
	}
}

// contract: cli.plugin.installed-refuses-package
func TestReadInstalledRefusesAPackageField(t *testing.T) {
	config := t.TempDir()
	installed := filepath.Join(config, "plugins", "installed.json")
	if err := os.MkdirAll(filepath.Dir(installed), 0o755); err != nil {
		t.Fatal(err)
	}
	text := `{"format": 3, "plugins": {"side": {"package": "plugin-side", "version": "1.0.0", "path": "plugins/side/1.0.0", "enabled": false, "sidecars": {}}}, "sidecars": {}}`
	if err := os.WriteFile(installed, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	_, err := sok.ReadInstalled(config)
	if err == nil || err.Error() != installed+": plugins/installed.json side: unknown field package" {
		t.Fatalf("installed.json with package: %v", err)
	}
}

// mismatchedIndex writes an index.json, without `registry build`, whose plugin probe has one release of version 0.2.0.
// The release holds a plugin.json that names the plugin other, so the index does not match the release.
func mismatchedIndex(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	writeTree(t, dir, map[string]string{
		"package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}`,
		"plugin.json":  `{"id": "other", "maker": "soksak", "name": "Other", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}`,
	})
	releases := t.TempDir()
	result := support.PackRelease(t, dir, releases)
	index := t.TempDir()
	writeTree(t, index, map[string]string{
		"index.json": `{"format": 4, "plugins": [{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
			"license": "MIT", "repository": "https://github.com/soksak-app/probe", "maker": "soksak", "categories": [], "updated": "2026-11-28", "installs": 7, "versions": [{"version": "0.2.0",
			"release": {"url": "` + support.FileURL(result["release"]) + `", "sha256": "` + result["sha256"] + `"},
			"engines": {"soksak": "^0.0.2"}, "sidecars": {}, "plugins": {}}]}], "sidecars": [], "packs": [],
			"revoked": {"plugins": [], "sidecars": []}}`,
	})
	return filepath.Join(index, "index.json")
}

// contract: install.plugin-id.mismatch-refused
func TestPluginInstallRefusesAReleaseWhosePluginIDDiffers(t *testing.T) {
	index := mismatchedIndex(t)
	config := t.TempDir()
	runJSON(t, "registry", "use", index, "--config-dir", config)
	_, err := sok.RunPluginAction(config, "install", "probe", "0.0.2", mustPlatform(t), sok.Running{})
	rejects(t, err, "plugin.json id other differs from the installed plugin probe")
	if exists(filepath.Join(config, "plugins", "installed.json")) || exists(filepath.Join(config, "plugins", "probe")) {
		t.Fatal("a refused install wrote to the configuration directory")
	}
}

// contract: install.plugin-id.mismatch-refused
func TestReadInstalledRefusesAPluginWhosePluginIDDiffers(t *testing.T) {
	config := t.TempDir()
	writeTree(t, config, map[string]string{
		"plugins/installed.json":           `{"format": 3, "plugins": {"probe": {"version": "0.2.0", "path": "plugins/probe/0.2.0", "enabled": true, "sidecars": {}}}, "sidecars": {}}`,
		"plugins/probe/0.2.0/package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}`,
		"plugins/probe/0.2.0/plugin.json":  `{"id": "other", "maker": "soksak", "name": "Other", "description": "Sample.", "contributes": {"lib.point": [{"range": "^1.0.0", "module": "ui/b.js"}]}}`,
	})
	_, err := sok.ReadInstalled(config)
	rejects(t, err, "plugin.json id other differs from the installed plugin probe")
}

// schemaOutsideSubsetIndex is an index.json written without `registry build` whose plugin probe has one release of
// version 0.2.0. The release is not read: the test extracts its folder first, so installation reads its plugin.json.
func schemaOutsideSubsetIndex(t *testing.T) string {
	t.Helper()
	index := t.TempDir()
	writeTree(t, index, map[string]string{
		"index.json": `{"format": 4, "plugins": [{"id": "probe", "package": "@scope/plugin-probe", "name": "Probe", "description": "검사용 plugin.",
			"license": "MIT", "repository": "https://github.com/soksak-app/probe", "maker": "soksak", "categories": [], "updated": "2026-11-28", "installs": 7, "versions": [{"version": "0.2.0",
			"release": {"url": "file:///nonexistent/probe-0.2.0.tgz", "sha256": "` + strings.Repeat("0", 64) + `"},
			"engines": {"soksak": "^0.0.2"}, "sidecars": {}, "plugins": {}}]}], "sidecars": [], "packs": [],
			"revoked": {"plugins": [], "sidecars": []}}`,
	})
	return filepath.Join(index, "index.json")
}

// contract: install.plugin-json.refuses-schema-outside-subset
func TestPluginInstallRefusesAManifestWithASchemaOutsideTheSubset(t *testing.T) {
	index := schemaOutsideSubsetIndex(t)
	config := t.TempDir()
	runJSON(t, "registry", "use", index, "--config-dir", config)
	writeTree(t, filepath.Join(config, "plugins/probe/0.2.0"), map[string]string{
		"package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}`,
		"plugin.json":  `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "surface": {"params": {"type": "object", "additionalProperties": false}}}`,
	})
	_, err := sok.RunPluginAction(config, "install", "probe", "0.0.2", mustPlatform(t), sok.Running{})
	rejects(t, err, "plugin probe surface params: unknown field additionalProperties")
	if exists(filepath.Join(config, "plugins", "installed.json")) {
		t.Fatal("a refused install wrote installed.json")
	}
}

// contract: install.stored.no-migration
func TestManifestDeclaringMigrationsIsRefusedAsAnUnknownMember(t *testing.T) {
	index := schemaOutsideSubsetIndex(t)
	config := t.TempDir()
	runJSON(t, "registry", "use", index, "--config-dir", config)
	writeTree(t, filepath.Join(config, "plugins/probe/0.2.0"), map[string]string{
		"package.json": `{"name": "@scope/plugin-probe", "version": "0.2.0", "engines": {"soksak": "^0.0.2"}, "files": ["plugin.json"]}`,
		"plugin.json":  `{"id": "probe", "maker": "soksak", "name": "Probe", "description": "Sample.", "migrations": [{"from": "0.1.0", "module": "ui/migrate.js"}]}`,
	})
	_, err := sok.RunPluginAction(config, "install", "probe", "0.0.2", mustPlatform(t), sok.Running{})
	rejects(t, err, "plugin.json: unknown field migrations")
	if exists(filepath.Join(config, "plugins", "installed.json")) {
		t.Fatal("a refused install wrote installed.json")
	}
}

// stateIndexPlugins decodes the index of the plugin state JSON text into the plugin entries.
func stateIndexPlugins(t *testing.T, text string) []map[string]any {
	t.Helper()
	var state map[string]any
	if err := json.Unmarshal([]byte(text), &state); err != nil {
		t.Fatal(err)
	}
	index, ok := state["index"].(map[string]any)
	if !ok {
		t.Fatalf("state index = %s", text)
	}
	plugins, ok := index["plugins"].([]any)
	if !ok {
		t.Fatalf("state index plugins = %s", text)
	}
	var entries []map[string]any
	for _, plugin := range plugins {
		entries = append(entries, plugin.(map[string]any))
	}
	return entries
}

// contract: cli.plugin.state-index-fields
func TestPluginsStateCarriesTheMakerCategoriesAndUpdatedOfEachPlugin(t *testing.T) {
	config := t.TempDir()
	index := pluginVersions(t, "0.2.0")
	runJSON(t, "registry", "use", index, "--config-dir", config)
	entries := stateIndexPlugins(t, stateJSON(t, config))
	if len(entries) != 1 {
		t.Fatalf("state index plugins = %v", entries)
	}
	entry := entries[0]
	if entry["maker"] != "soksak" {
		t.Fatalf("maker = %v", entry["maker"])
	}
	if categories, ok := entry["categories"].([]any); !ok || len(categories) != 0 {
		t.Fatalf("categories = %v", entry["categories"])
	}
	if updated, _ := entry["updated"].(string); !regexp.MustCompile(`^[0-9]{4}-[0-9]{2}-[0-9]{2}$`).MatchString(updated) {
		t.Fatalf("updated = %v", entry["updated"])
	}
}

// contract: cli.plugin.state-index-format-error
func TestPluginsStateHoldsTheFormatErrorOfAnIndexOfAnotherFormat(t *testing.T) {
	config := t.TempDir()
	index := filepath.Join(config, "index.json")
	writeTree(t, config, map[string]string{
		"index.json":            `{"format":2,"plugins":[],"sidecars":[],"packs":[],"revoked":{"plugins":[],"sidecars":[]}}`,
		"plugins/registry.json": `{"format":1,"index":"` + support.FileURL(index) + `"}`,
	})
	if text := stateJSON(t, config); !strings.Contains(text, `"index":{"error":`+jsonText(t, index+": registry index: format must be 4, found 2")+`}`) {
		t.Fatalf("state with a format 2 index = %s", text)
	}
}
