package host

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// grantFixture writes a configuration folder with the enabled plugin tty, whose plugin.json grants the folder setting assets to
// the sidecar, and the common settings file that holds the value of the setting in the plugin-key form tty.assets.
func grantFixture(t *testing.T, config, sidecar, value string) {
	t.Helper()
	files := map[string]string{
		"plugins/installed.json": `{"format": 3, "plugins": {"tty": {"version": "0.1.0", "path": "plugins/tty/0.1.0", "enabled": true, "sidecars": {"@SIDECAR@": "^0.1.0"}}},
			"sidecars": {"@SIDECAR@": {"version": "0.1.2", "path": "@PATH@"}}}`,
		"plugins/tty/0.1.0/package.json": `{"name": "@scope/plugin-tty"}`,
		"plugins/tty/0.1.0/plugin.json": `{"id": "tty", "dependencies": {"@SIDECAR@": "^0.1.0"},
			"settings": [{"id": "main", "label": "Main", "description": "Main settings.", "sections": [{"id": "s", "label": "S",
				"items": [{"component": "Folder", "key": "assets", "label": "Assets", "command": "assets.choose", "default": "~/assets", "scope": "global"}]}]}],
			"grants": [{"sidecar": "@SIDECAR@", "setting": "assets"}]}`,
	}
	if value != "" {
		files["settings.json"] = `{"format": 1, "tty.assets": ` + value + `}`
	} else {
		files["settings.json"] = `{"format": 1}`
	}
	// The grant sidecar declares grant true in its sidecar.json, which the manifest reader checks.
	files["sidecars/"+strings.ReplaceAll(strings.TrimPrefix(sidecar, "@"), "/", "-")+"/0.1.2/darwin-arm64/sidecar.json"] = `{"executable": "build/worker", "protocol": 1, "displayName": "soksak://sidecar/probe", "grant": true}`
	for name, content := range files {
		// The installed folder of a sidecar is sidecars/<name without @ and with / read as -, the version and the platform.
		path := "sidecars/" + strings.ReplaceAll(strings.TrimPrefix(sidecar, "@"), "/", "-") + "/0.1.2/darwin-arm64"
		content = strings.ReplaceAll(strings.ReplaceAll(content, "@PATH@", path), "@SIDECAR@", sidecar)
		file := filepath.Join(config, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
}

// jsonString writes text as a JSON string, the form of a value of settings.json, which writes each backslash of a Windows path
// as an escape.
func jsonString(t *testing.T, text string) string {
	t.Helper()
	value, err := json.Marshal(text)
	if err != nil {
		t.Fatal(err)
	}
	return string(value)
}

// contract: sidecars.requests.resolves-grant-folder, sidecars.requests.refuses-grant-folder
func TestResolveGrantFolderNamesTheFolderOrRefusesIt(t *testing.T) {
	home, err := os.UserHomeDir()
	if err != nil {
		t.Fatal(err)
	}
	folder := t.TempDir()
	cases := []struct {
		name  string
		value string // the JSON value of tty.assets in settings.json; empty leaves the setting unset
		key   string
		want  string // the granted folder, or the refusal text when it starts with "plugin "
	}{
		{"undeclared key", jsonString(t, folder), "nothere", "plugin tty grant nothere: not declared"},
		{"unset value", "", "assets", "plugin tty grant assets: folder is not set"},
		{"empty value", `""`, "assets", "plugin tty grant assets: folder is not set"},
		{"relative value", `"relative/dir"`, "assets", "plugin tty grant assets: relative/dir is not an absolute path"},
		{"user of another account", `"~other/dir"`, "assets", "plugin tty grant assets: ~other/dir is not an absolute path"},
		{"value longer than 2048 characters", jsonString(t, filepath.Join(folder, strings.Repeat("a", 2048))), "assets", "plugin tty grant assets: folder value is longer than 2048 characters"},
		{"missing folder", jsonString(t, filepath.Join(folder, "missing")), "assets", "plugin tty grant assets: " + filepath.Join(folder, "missing") + " is not a directory"},
		{"home folder", `"~/"`, "assets", "plugin tty grant assets: " + home + " is not grantable"},
		{"configuration folder", "", "assets", ""},
		{"folder", jsonString(t, folder), "assets", folder},
		{"number value", "5", "assets", "plugin tty grant assets: number is not an absolute path"},
		{"array value", "[]", "assets", "plugin tty grant assets: array is not an absolute path"},
	}
	for _, c := range cases {
		config := t.TempDir()
		value := c.value
		if c.name == "configuration folder" {
			value = jsonString(t, config)
			c.want = "plugin tty grant assets: " + config + " is not grantable"
		}
		grantFixture(t, config, "@scope/sidecar-worker", value)
		got, err := resolveGrantFolder(config, "tty", "@scope/sidecar-worker", c.key)
		want := c.want
		if strings.HasPrefix(want, "plugin ") {
			if err == nil || err.Error() != want {
				t.Errorf("%s: error = %v, want %q", c.name, err, want)
			}
			continue
		}
		if err != nil {
			t.Errorf("%s: refused: %v", c.name, err)
			continue
		}
		if real, _ := filepath.EvalSymlinks(want); got != real {
			t.Errorf("%s: folder = %q, want %q", c.name, got, real)
		}
	}
}

// contract: sidecars.requests.refuses-grant-folder
func TestResolveGrantFolderRefusesAFolderThatCannotBeRead(t *testing.T) {
	config := t.TempDir()
	// The user has no access to the parent of the folder: on macOS and Linux its mode is 0000, and on Windows its access list is
	// empty, which the folder in it takes as well.
	parent := t.TempDir()
	folder := filepath.Join(parent, "assets")
	if err := os.Mkdir(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	allow, err := testplatform.DenyFolder(parent)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := allow(); err != nil {
			t.Error(err)
		}
	})
	grantFixture(t, config, "@scope/sidecar-worker", jsonString(t, folder))
	// A process of uid 0 passes the mode, so the read runs bound by the file permission bits.
	if permissions := testplatform.WithFilePermissions(func() {
		_, err = resolveGrantFolder(config, "tty", "@scope/sidecar-worker", "assets")
	}); permissions != nil {
		t.Fatal(permissions)
	}
	want := "plugin tty grant assets: " + folder + " cannot be read: "
	if err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("error = %v, want the prefix %q", err, want)
	}
}

// contract: sidecars.requests.refuses-grant-folder
func TestResolveGrantFolderNamesAnUnknownHomeFolder(t *testing.T) {
	setHome(t, "")
	config := t.TempDir()
	grantFixture(t, config, "@scope/sidecar-worker", `"~/assets"`)
	_, err := resolveGrantFolder(config, "tty", "@scope/sidecar-worker", "assets")
	if want := "plugin tty grant assets: the home folder is unknown"; err == nil || err.Error() != want {
		t.Fatalf("error = %v, want %q", err, want)
	}
}

// contract: sidecars.requests.refuses-grant-folder
func TestResolveGrantFolderRefusesTheRootOfTheFileSystem(t *testing.T) {
	// The root of the file system of a temporary folder: / on macOS and Linux, the root of its volume on Windows.
	root, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	for filepath.Dir(root) != root {
		root = filepath.Dir(root)
	}
	value, err := json.Marshal(root)
	if err != nil {
		t.Fatal(err)
	}
	config := t.TempDir()
	grantFixture(t, config, "@scope/sidecar-worker", string(value))
	_, err = resolveGrantFolder(config, "tty", "@scope/sidecar-worker", "assets")
	if want := "plugin tty grant assets: " + root + " is not grantable"; err == nil || err.Error() != want {
		t.Fatalf("error = %v, want %q", err, want)
	}
}
