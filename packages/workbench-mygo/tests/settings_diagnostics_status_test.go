package workbench_test

import "testing"

// The status core.diagnostics is true when the trace is on and every class of the policy is at trace, and the debug switch of the
// page Diagnostics shows the same value (docs/spec/settings.md#diagnostic-switch).
func TestTheDiagnosticsStatusFollowsTheDebugSwitch(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "diag"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	if status[bool](t, f, "core.diagnostics") {
		t.Fatal("core.diagnostics is true before the trace is turned on")
	}
	if debugSwitchOn(t, f) {
		t.Fatal("the debug switch is on before the trace is turned on")
	}

	f.run("core.settings.debug", map[string]any{"on": true})
	f.settle()
	if !status[bool](t, f, "core.diagnostics") {
		t.Fatal("core.diagnostics is false after core.settings.debug on")
	}
	if !debugSwitchOn(t, f) {
		t.Fatal("the debug switch is off after core.settings.debug on")
	}

	f.run("core.settings.debug", map[string]any{"on": false})
	f.settle()
	if status[bool](t, f, "core.diagnostics") {
		t.Fatal("core.diagnostics is true after core.settings.debug off")
	}
	if debugSwitchOn(t, f) {
		t.Fatal("the debug switch is on after core.settings.debug off")
	}
}

// debugSwitchOn reads the on state of the control core.settings-tab.debug from the status of the settings tab.
func debugSwitchOn(t *testing.T, f *shellFixture) bool {
	t.Helper()
	tab := status[map[string]any](t, f, "core.settings-tab")
	controls, ok := tab["controls"].([]any)
	if !ok {
		t.Fatalf("the settings tab status has no controls: %v", tab)
	}
	for _, item := range controls {
		control := item.(map[string]any)
		if control["name"] == "core.settings-tab.debug" {
			on, ok := control["on"].(bool)
			if !ok {
				t.Fatalf("the debug switch has no boolean on: %v", control)
			}
			return on
		}
	}
	t.Fatal("the settings tab status has no control core.settings-tab.debug")
	return false
}
