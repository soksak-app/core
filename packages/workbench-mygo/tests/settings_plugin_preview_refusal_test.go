package workbench_test

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The refusal of the shared case file of the page before installation (docs/spec/cases/settings-plugin-preview.json,
// docs/spec/settings.md#menu): core.settings-tab.plugin refuses a plugin that the plugin state does not list with its code and its error,
// and the tab still shows Browse.
// contract: settings.plugins.page-before-installation
func TestTheSharedPreviewRefusalRefusesAPluginThatTheStateDoesNotList(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-plugin-preview.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		State   map[string]any `json:"state"`
		Refusal struct {
			Params map[string]any `json:"params"`
			Code   int            `json:"code"`
			Error  string         `json:"error"`
		} `json:"refusal"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatalf("settings-plugin-preview.json: %v", err)
	}
	f := pluginShell(t, &pluginsHost{answer: file.State}, "")
	f.run("core.settings.open", nil)
	f.run("core.settings-tab.nav", map[string]any{"page": "browse"})
	params, err := json.Marshal(file.Refusal.Params)
	if err != nil {
		t.Fatal(err)
	}
	_, err = f.shell.Registry().Run("core.settings-tab.plugin", params)
	var refusal *workbench.Refusal
	if !errors.As(err, &refusal) || refusal.Code != file.Refusal.Code || refusal.Message != file.Refusal.Error {
		t.Fatalf("a plugin that the state does not list is refused with %v, want %d %q", err, file.Refusal.Code, file.Refusal.Error)
	}
	if page := f.tabStatus().Page; page != "browse" {
		t.Fatalf("the tab shows the page %q after the refusal", page)
	}
}
