package workbench_test

import "testing"

// The page Diagnostics shows the description that the declaration gives it under its title, as the web host does
// (docs/spec/settings.md#pages).
func TestThePageDiagnosticsShowsItsDeclaredDescription(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "diag"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	if _, ok := f.tester.Find("문제를 추적할 때만 켠다."); !ok {
		t.Errorf("the page 진단 shows no description under its title; the texts are %q", f.tester.Texts())
	}
}
