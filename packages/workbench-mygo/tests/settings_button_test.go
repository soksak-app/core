package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A Button item of a plugin page is the Button of the component set: a primary or a standard button is the field height of 28 points,
// and a small one is the button-sm-h height of 24 points (docs/spec/settings.md#controls, docs/spec/cases/form-components-sheet.json).
func TestAButtonItemOfAPluginPageDrawsAtTheSheetHeights(t *testing.T) {
	document := `{"plugins":[` + categoryPlugin("decl", declarationPage(
		`{"component":"Button","label":"Run","command":"core.settings.open","variant":"primary"},`+
			`{"component":"Button","label":"Small","command":"core.settings.open","size":"sm"},`+
			`{"component":"Button","label":"Off","disabled":true}`)+
		``) + `]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	f.clickQuiet("core.chrome.settings", "")
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.clickQuiet("core.settings-tab.plugin", "plugin:decl")
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	metric := func(name string) float32 {
		value, ok := declared.Metric(name)
		if !ok {
			t.Fatalf("workbench.json declares no metric %s", name)
		}
		return float32(value)
	}
	field, small := metric("field-h"), metric("button-sm-h")
	// The buttons of the page are the nodes of the element in declaration order: Run, Small and Off.
	nodes := exposedNodesOf(f.tester.ElementTree(), "core.settings-tab.button")
	want := []float32{field, small, field}
	if len(nodes) != len(want) {
		t.Fatalf("the page has %d buttons, want %d", len(nodes), len(want))
	}
	for i, node := range nodes {
		if node.Bounds.H != want[i] {
			t.Errorf("button %d is %v points high, want %v", i, node.Bounds.H, want[i])
		}
	}
}
