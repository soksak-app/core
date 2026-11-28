package sok

import (
	"fmt"
	"testing"
)

// valuesManifest is a valid view plugin whose settings page holds one item of the component with count values.
func valuesManifest(component string, count int) map[string]any {
	values := make([]any, count)
	for i := range values {
		values[i] = map[string]any{"value": fmt.Sprintf("value%d", i), "label": fmt.Sprintf("Value %d", i)}
	}
	item := map[string]any{"component": component, "key": "probe.value", "label": "Value", "description": "Choose.", "default": "value0", "values": values}
	page := map[string]any{"id": "probe", "label": "Probe", "description": "Probe settings.",
		"sections": []any{map[string]any{"id": "main", "label": "Main", "description": "Main section.", "items": []any{item}}}}
	return map[string]any{
		"id":          "probe",
		"maker":       "soksak",
		"name":        "Probe",
		"description": "Sample.",
		"surface":     map[string]any{"composition": map[string]any{"kind": "view", "page": "ui/page.html"}},
		"mark":        "P",
		"icon":        "<svg></svg>",
		"settings":    []any{page},
	}
}

// contract: plugins.setting.select-takes-two-or-more-values
// A Select takes two or more values and a Segmented takes two or three, as the spec states (docs/spec/settings.md#declarations).
func TestSelectTakesTwoOrMoreValuesAndSegmentedTwoOrThree(t *testing.T) {
	for _, count := range []int{2, 3} {
		if err := ValidateManifest(valuesManifest("Select", count)); err != nil {
			t.Fatalf("a Select of %d values is refused: %v", count, err)
		}
	}
	if err := ValidateManifest(valuesManifest("Select", 1)); err == nil || err.Error() != "plugin probe: plugin.json settings: page probe, section main, item 0: component Select takes 2 or more values" {
		t.Fatalf("a Select of 1 value gives %v, want the two-or-more reason", err)
	}
	if err := ValidateManifest(valuesManifest("Segmented", 3)); err != nil {
		t.Fatalf("a Segmented of 3 values is refused: %v", err)
	}
	if err := ValidateManifest(valuesManifest("Segmented", 4)); err == nil || err.Error() != "plugin probe: plugin.json settings: page probe, section main, item 0: component Segmented takes 2 or 3 values" {
		t.Fatalf("a Segmented of 4 values gives %v, want the two-or-three reason", err)
	}
}
