package workbench_test

import (
	"strconv"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// setDeclaredStep sets the declared step of the row with key in the settings catalog and reports whether the catalog holds that row.
func setDeclaredStep(catalog *workbench.SettingsCatalog, key string, step int) bool {
	for page := range catalog.Rows.Groups {
		for group := range catalog.Rows.Groups[page] {
			rows := catalog.Rows.Groups[page][group].Rows
			for i := range rows {
				if rows[i].Key == key {
					rows[i].Step = &step
					return true
				}
			}
		}
	}
	return false
}

// notificationNumber is the value of the notification setting with key, read from the settings status.
func notificationNumber(t *testing.T, f *shellFixture, key string) int {
	t.Helper()
	control, ok := notificationControls(f)[key]
	if !ok || control.Value == nil {
		t.Fatalf("the notification control %s has no value", key)
	}
	number, err := strconv.Atoi(*control.Value)
	if err != nil {
		t.Fatalf("the notification control %s holds %q: %v", key, *control.Value, err)
	}
	return number
}

// A stepper of a notification row moves its value by the declared step of the row. The fixture declaration gives the toast duration a
// step of 2 and the shipped declaration keeps its row without a step (docs/spec/settings.md#declaration).
func TestTheNotificationStepperMovesByItsDeclaredStep(t *testing.T) {
	catalog := embeddedCatalog(t)
	if !setDeclaredStep(catalog, "problemToastDismissSeconds", 2) {
		t.Fatal("the declaration has no row problemToastDismissSeconds")
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	f := startedShellOf(t, acme(), declared.WithSettings(catalog))
	f.settle()
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()
	f.click("core.settings-tab.set", "autoDismissProblemToasts")
	f.settle()

	before := notificationNumber(t, f, "problemToastDismissSeconds")
	f.click("core.settings-tab.step", "problemToastDismissSeconds:up")
	f.settle()
	if after := notificationNumber(t, f, "problemToastDismissSeconds"); after != before+2 {
		t.Fatalf("the plus of a row with the declared step 2 moved the value from %d to %d, want %d", before, after, before+2)
	}
}
