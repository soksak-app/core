package workbench

import (
	"testing"
)

// The application observes the system appearance once: it reads the flag and registers one watch, and each change of the flag reaches
// the workbench through the application step of the main thread.
func TestAppObservesTheSystemAppearanceOnce(t *testing.T) {
	dark := true
	reads, watches := 0, 0
	var changed func(bool)
	options := AppOptions{
		Post:   func(task func()) { task() },
		Report: func(string) {},
		SystemAppearance: func() (bool, error) {
			reads++
			return dark, nil
		},
		WatchAppearance: func(report func(bool)) error {
			watches++
			changed = report
			return nil
		},
	}
	app, err := NewApp(options)
	if err != nil {
		t.Fatal(err)
	}
	app.observeAppearance()
	app.observeAppearance()
	if !app.SystemDark() || reads != 1 || watches != 1 {
		t.Fatalf("SystemDark %v, reads %d, watches %d; want dark, one read and one watch", app.SystemDark(), reads, watches)
	}
	changed(false)
	if app.SystemDark() {
		t.Fatal("a change to light did not reach the application")
	}
}

// NewApp refuses an application without the appearance operations, so a host that cannot follow the mode system fails at start.
func TestNewAppRefusesMissingAppearanceOperations(t *testing.T) {
	if _, err := NewApp(AppOptions{Post: func(task func()) { task() }}); err == nil {
		t.Fatal("NewApp accepted options without the appearance operations")
	}
}
