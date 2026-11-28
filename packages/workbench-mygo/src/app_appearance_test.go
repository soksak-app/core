package workbench

import (
	"testing"
)

// Each value of the system appearance that the application observes reaches the application, and the mode system reads the last one.
// The values come from the observer of the platform through ObserveAppearance, which the start of the application calls.
func TestAppAppliesEachSystemAppearanceValue(t *testing.T) {
	app, err := NewApp(AppOptions{
		Post:             func(task func()) { task() },
		Report:           func(string) {},
		SystemAppearance: func() (bool, error) { return false, nil },
		WatchAppearance:  func(func(bool)) error { return nil },
	})
	if err != nil {
		t.Fatal(err)
	}
	app.applySystemAppearance(true)
	if !app.SystemDark() {
		t.Fatal("the dark value did not reach the application")
	}
	app.applySystemAppearance(false)
	if app.SystemDark() {
		t.Fatal("the light value did not reach the application")
	}
}

// NewApp refuses an application without the appearance operations, so a host that cannot follow the mode system fails at start.
func TestNewAppRefusesMissingAppearanceOperations(t *testing.T) {
	if _, err := NewApp(AppOptions{Post: func(task func()) { task() }}); err == nil {
		t.Fatal("NewApp accepted options without the appearance operations")
	}
}
