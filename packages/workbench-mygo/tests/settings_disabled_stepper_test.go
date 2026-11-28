package workbench_test

import "testing"

// stepperShell opens the behavior page, which holds the notices group, with the toast dismiss delay at seconds and the project scope set,
// which disables that global-only stepper and keeps its common value. The toast switch is on, so the delay is enabled in the common scope.
func stepperShell(t *testing.T, seconds float64) *shellFixture {
	t.Helper()
	project := storedProject(tab("tab-aaaaaa", "other"))
	stored := &storedHost{projects: []map[string]any{project}, common: map[string]any{
		"memorySaver": false, "autoDismissProblemToasts": true, "problemToastDismissSeconds": seconds,
	}}
	f := newTabShell(t, stored)
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	return f.shellFixture
}

// A disabled Stepper dims its box at the disabled opacity of an input, .set-stepper.is-disabled (set-input-disabled-opacity 0.5).
func TestADisabledStepperBoxDrawsAtTheDisabledInputOpacity(t *testing.T) {
	f := stepperShell(t, 5)
	assertDisabledAt(t, f, "core.settings-tab.number-value", "problemToastDismissSeconds", 0.5, buttonBody, buttonRow)
}
