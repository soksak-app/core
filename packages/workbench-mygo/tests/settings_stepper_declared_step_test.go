package workbench_test

import "testing"

// The plus of a stepper of a declared Number moves its value by the step that the row declares, here 5, not by 1
// (docs/spec/settings.md#declaration).
func TestThePlusOfANumberStepperMovesByItsDeclaredStep(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Number","label":"개수","key":"count","default":10,"min":0,"max":100,"step":5}`)
	f.click("core.settings-tab.step", "acme.count:up")
	if got := f.settingValues()["acme.count"]; got != 15.0 {
		t.Fatalf("the plus of a Number that declares step 5 set the value to %v, want 15", got)
	}
}
