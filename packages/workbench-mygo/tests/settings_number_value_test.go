package workbench_test

import "testing"

// The value field of a Number component is the input core.settings-tab.number-value, keyed by the setting key, as the web page
// exposes it; its wrapper is core.settings-tab.stepper keyed by the same item (docs/spec/exposure.md).
func TestTheNumberFieldOfTheLookPageExposesItsValueByTheSettingKey(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	tree := f.tester.ElementTree()
	if _, ok := exposedNode(tree, "core.settings-tab.number-value", "size"); !ok {
		t.Fatalf("no value field core.settings-tab.number-value with the key size in %q", f.tester.Texts())
	}
	if _, ok := exposedNode(tree, "core.settings-tab.stepper", "size:value"); ok {
		t.Fatal("the value field is still exposed as core.settings-tab.stepper with the key size:value")
	}
}
