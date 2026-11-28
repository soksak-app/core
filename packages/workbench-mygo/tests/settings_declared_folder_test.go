package workbench_test

import (
	"encoding/json"
	"strings"
	"testing"
)

// folderItem is a Folder item of the plugin page of acme, whose button runs the core folder dialog.
const folderItem = `{"component":"Folder","label":"작업 폴더","key":"work","default":"~/Work","command":"core.settings.choose-folder"}`

// A Folder of a plugin page shows the stored path of its key in the mono font at the smallest size, and the button Browse runs its command
// with the stored key and the scope, which stores the chosen folder (docs/spec/settings.md#controls).
func TestAFolderOfAPluginPageShowsItsPathAndStoresTheChosenFolder(t *testing.T) {
	f := declaredPluginPage(t, folderItem)
	if !f.tester.HasText("~/Work") {
		t.Fatalf("the Folder does not show its default path: %q", f.tester.Texts())
	}
	f.click("core.settings-tab.choose-folder", "acme.work")
	f.settle()
	if got := f.settingValues()["acme.work"]; got != "/chosen" {
		t.Fatalf("the chosen folder of acme.work is %v", got)
	}
	if !f.tester.HasText("/chosen") {
		t.Fatalf("the Folder does not show the chosen path: %q", f.tester.Texts())
	}
}

// A Folder stores an absolute path or a path that starts with ~/ of at most 2048 characters, and another value is refused with the reason
// of the web workbench (docs/spec/settings.md#controls).
func TestAFolderOfAPluginPageRefusesAValueOutsideItsForm(t *testing.T) {
	f := declaredPluginPage(t, folderItem)
	for _, value := range []any{"relative/path", "", 7, "/" + strings.Repeat("a", 2048)} {
		_, err := f.shell.Registry().Run("core.settings.change", json.RawMessage(mustJSON(t, map[string]any{"key": "acme.work", "value": value, "scope": "common"})))
		want := "Invalid setting acme.work: folder value must be an absolute path or a path that starts with ~/"
		if err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("the folder %v of acme.work: %v", value, err)
		}
	}
	for _, value := range []string{"/abs/path", "~/Other"} {
		if _, err := f.shell.Registry().Run("core.settings.change", json.RawMessage(mustJSON(t, map[string]any{"key": "acme.work", "value": value, "scope": "common"}))); err != nil {
			t.Errorf("the folder %s of acme.work is refused: %v", value, err)
		}
	}
}
