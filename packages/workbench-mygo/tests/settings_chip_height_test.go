package workbench_test

import "testing"

// A value chip of the settings is the .set-chip of the component set: 24 points high (set-chip-h), with the border of the rule color
// (docs/spec/settings.md#controls).
func TestAValueChipIsTheChipHeightOfTheComponentSet(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Chip","label":"칩","values":[{"value":"dom","label":"DOM"},{"value":"css","label":"CSS"}],`+
		`"command":"core.settings.open","remove":true}`)
	chip, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.value-chip", "dom")
	if !ok {
		t.Fatalf("no chip dom: %q", f.tester.Texts())
	}
	if want := float32(24); chip.Bounds.H != want {
		t.Fatalf("the chip dom is %v points high, want set-chip-h %v", chip.Bounds.H, want)
	}
}
