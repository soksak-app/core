package sok

import (
	"encoding/json"
	"testing"
)

// dependsOnManifest returns the manifest of a page with a Toggle and a Number whose dependsOn is the value given.
func dependsOnManifest(dependsOn any) map[string]any {
	manifest := valuesManifest("Select", 2)
	section := manifest["settings"].([]any)[0].(map[string]any)["sections"].([]any)[0].(map[string]any)
	section["items"] = []any{
		map[string]any{"component": "Toggle", "key": "probe.saver", "label": "Saver", "default": true},
		map[string]any{"component": "Number", "key": "probe.delay", "label": "Delay", "default": json.Number("5"), "min": json.Number("1"), "max": json.Number("60"), "dependsOn": dependsOn},
	}
	return manifest
}

// contract: plugins.setting.depends-on-names-a-toggle
// An item dependsOn is the key of a Toggle of the same page; any other dependsOn is refused with the page, the section and the item
// (docs/spec/settings.md#declarations).
func TestDependsOnNamesTheKeyOfAToggleOfThePage(t *testing.T) {
	if err := ValidateManifest(dependsOnManifest("probe.saver")); err != nil {
		t.Fatalf("a dependsOn that names the Toggle of the page is refused: %v", err)
	}
	want := "plugin probe: plugin.json settings: page probe, section main, item 1: dependsOn must name the key of a Toggle of the page"
	for _, dependsOn := range []any{map[string]any{"key": "probe.saver", "value": true}, "probe.missing", "probe.delay"} {
		if err := ValidateManifest(dependsOnManifest(dependsOn)); err == nil || err.Error() != want {
			t.Fatalf("the dependsOn %v gives %v, want %q", dependsOn, err, want)
		}
	}
}
