package workbench

import (
	"encoding/json"
	"testing"
)

// The global keys are the keys of the items with scope global in settingsPages, so workbench.json lists none, and a declaration with
// the list settings.global is refused with the file and the member (docs/spec/settings.md#values).
func TestADeclarationWithSettingsGlobalIsRefused(t *testing.T) {
	var declaration map[string]any
	if err := json.Unmarshal(workbenchFile, &declaration); err != nil {
		t.Fatal(err)
	}
	settings := declaration["settings"].(map[string]any)
	if _, has := settings["global"]; has {
		t.Fatal("workbench.json lists settings.global, which the global keys of the items replace")
	}
	if _, err := parseSettingsCatalog(workbenchFile); err != nil {
		t.Fatalf("the current declaration is refused: %v", err)
	}
	settings["global"] = []any{"textSize"}
	earlier, err := json.Marshal(declaration)
	if err != nil {
		t.Fatal(err)
	}
	_, err = parseSettingsCatalog(earlier)
	if err == nil || err.Error() != "workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages" {
		t.Fatalf("a declaration with settings.global gives %v", err)
	}
}
