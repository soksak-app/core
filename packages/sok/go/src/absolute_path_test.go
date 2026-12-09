package sok

// An absolute path of an operating system is judged by one text rule that accepts the absolute form of every system that a host runs
// on, because the readers of the page cannot read the system of the host (docs/spec/hosts.md#absolute-paths). The cases are those of
// packages/plugin-api/test/absolute-path.test.mjs.

import (
	"slices"
	"strings"
	"testing"
)

var (
	absolutePaths = []string{"/", "/home/a/plugins/alpha/1.0.0", `/\`, `C:\`, `C:\Users\a\plugins\alpha\1.0.0`, "d:/work", `\\server\share\plugins`,
		`\\?\C:\Users\a\plugins`}
	notAbsolutePaths = []string{"", "plugins/alpha/1.0.0", `plugins\alpha`, "./alpha", "~/alpha", "C:", "C:plugins", "//server/share", "/C:/x",
		`\\`, `\\\server`, `\alpha`, "/a\x00b", "C:\\a\x00b"}
)

// contract: cli.paths.absolute-path-of-either-system
func TestAnAbsolutePathIsTheAbsoluteFormOfAPOSIXSystemOrOfWindows(t *testing.T) {
	for _, path := range absolutePaths {
		if !IsAbsolutePath(path) {
			t.Errorf("%q was refused", path)
		}
	}
	for _, path := range notAbsolutePaths {
		if IsAbsolutePath(path) {
			t.Errorf("%q was accepted", path)
		}
	}
}

// contract: installed.document.acceptance-of-the-workbench
func TestAnInstalledPluginTakesTheFolderOfAHostOnAPOSIXSystemOrOnWindows(t *testing.T) {
	accept := func(folder string) AcceptedInstalled {
		t.Helper()
		plugin := map[string]any{"id": "alpha", "package": "plugin-alpha", "version": "1.0.0", "folder": folder, "manifest": map[string]any{
			"id": "alpha", "maker": "soksak", "name": "Alpha", "description": "검사용.", "contributes": map[string]any{},
		}}
		accepted, err := AcceptInstalledPlugins(map[string]any{"plugins": []any{plugin}})
		if err != nil {
			t.Fatal(err)
		}
		return accepted
	}
	for _, folder := range absolutePaths {
		if accepted := accept(folder); len(accepted.Plugins) != 1 || len(accepted.Errors) != 0 {
			t.Errorf("the folder %q was refused: %+v", folder, accepted.Errors)
		}
	}
	for _, folder := range notAbsolutePaths {
		accepted := accept(folder)
		if len(accepted.Plugins) != 0 || len(accepted.Errors) != 1 || accepted.Errors[0].Text != "installed-plugins.json: plugin alpha folder must be an absolute path" {
			t.Errorf("the folder %q was accepted or refused for another reason: %+v", folder, accepted)
		}
	}
}

// contract: cli.paths.folder-setting-is-absolute-or-under-the-home
func TestAFolderSettingValueIsAnAbsolutePathOfEitherSystemOrStartsWithTheHome(t *testing.T) {
	for _, value := range append(slices.Clone(absolutePaths), "~/Work") {
		if !IsSettingFolder(value) {
			t.Errorf("%q was refused", value)
		}
	}
	refused := []string{`~\Work`, `C:\` + strings.Repeat("a", 2046)}
	for _, path := range notAbsolutePaths {
		if path != "~/alpha" {
			refused = append(refused, path)
		}
	}
	for _, value := range refused {
		if IsSettingFolder(value) {
			t.Errorf("%q was accepted", value)
		}
	}
}
