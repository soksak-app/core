package workbench_test

import "testing"

// The debug row of the page Diagnostics is labeled as the declaration labels the item diagnostics.performance, as the design and the web host label it
// (docs/spec/settings.md#pages).
func TestTheDebugRowOfDiagnosticsIsLabeledAsDeclared(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "diag"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	if _, ok := f.tester.Find("디버그 기록"); !ok {
		t.Errorf("the page 진단 draws no row labeled 디버그 기록; the texts are %q", f.tester.Texts())
	}
}
