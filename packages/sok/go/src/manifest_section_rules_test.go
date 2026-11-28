package sok

import "testing"

// sectionRules returns the valid manifest of a Select item whose section takes the rules.
func sectionRules(rules []any) map[string]any {
	manifest := valuesManifest("Select", 2)
	section := manifest["settings"].([]any)[0].(map[string]any)["sections"].([]any)[0].(map[string]any)
	section["rules"] = rules
	return manifest
}

// A section takes the optional rules of the spec: minBelowMax and inRange name the items of the section (docs/spec/settings.md#declarations).
// contract: manifest.section.takes-min-below-max-and-in-range
func TestSectionTakesRulesThatNameMinBelowMaxAndInRange(t *testing.T) {
	rules := []any{
		map[string]any{"rule": "minBelowMax", "min": "probe.low", "max": "probe.high"},
		map[string]any{"rule": "inRange", "key": "probe.mid", "min": "probe.low", "max": "probe.high", "fix": true},
	}
	if err := ValidateManifest(sectionRules(rules)); err != nil {
		t.Fatalf("a section with valid rules is refused: %v", err)
	}
}

// A section rule that names no known rule is refused by name, with its position (docs/spec/settings.md#declarations).
// contract: manifest.section.refuses-an-unknown-rule
func TestSectionRefusesARuleThatNamesNoKnownRule(t *testing.T) {
	rules := []any{map[string]any{"rule": "sum", "min": "probe.low", "max": "probe.high"}}
	err := ValidateManifest(sectionRules(rules))
	want := "plugin probe: plugin.json settings: page probe, section main, rule 0: rule must be minBelowMax or inRange"
	if err == nil || err.Error() != want {
		t.Fatalf("the rule that names no known rule is accepted or refused by another name: %v", err)
	}
}
