package workbench

import (
	"encoding/json"
	"testing"
)

// The core pages are declared in settingsPages only, so a declaration whose rows member holds groups, the earlier second declaration of
// their rows, is refused with the file and the member (docs/spec/settings.md#declarations).
func TestADeclarationWithRowsGroupsIsRefused(t *testing.T) {
	var declaration map[string]any
	if err := json.Unmarshal(workbenchFile, &declaration); err != nil {
		t.Fatal(err)
	}
	if _, err := parseSettingsCatalog(workbenchFile); err != nil {
		t.Fatalf("the current declaration is refused: %v", err)
	}
	declaration["rows"].(map[string]any)["groups"] = map[string]any{"behavior": []any{}}
	earlier, err := json.Marshal(declaration)
	if err != nil {
		t.Fatal(err)
	}
	_, err = parseSettingsCatalog(earlier)
	if err == nil || err.Error() != "workbench.json: rows.groups is not read; the core pages are declared in settingsPages" {
		t.Fatalf("a declaration with rows.groups gives %v", err)
	}
}
