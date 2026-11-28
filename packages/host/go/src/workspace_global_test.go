package host

import "testing"

// An item with scope global is a global key without a list naming it, and a declaration with the list settings.global is refused
// with an error that names workbench.json (docs/spec/settings.md#values).
// contract: workspace.settings.global-keys-are-the-declared-list
func TestTheGlobalKeysAreTheItemsWithScopeGlobal(t *testing.T) {
	pages := `"settingsPages": [{"id": "probe", "sections": [{"id": "main", "items": [{"component": "Toggle", "key": "probe", "scope": "global"}, {"component": "Toggle", "key": "local"}]}]}]`
	keys, err := globalKeysOf([]byte(`{"settings": {}, ` + pages + `}`))
	if err != nil || len(keys) != 1 || keys[0] != "probe" {
		t.Fatalf("the global keys are %v, %v, want [probe]", keys, err)
	}
	want := "workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages"
	if _, err := globalKeysOf([]byte(`{"settings": {"global": ["probe"]}, ` + pages + `}`)); err == nil || err.Error() != want {
		t.Fatalf("a declaration with settings.global gives %v, want %q", err, want)
	}
}
