//go:build darwin

package darwin

// The application appearance of the Go module against the answers of the native library. The library reads the appearance of the
// application on the main thread, which a test of this package does not run, so the test replaces the bound functions with ones
// that answer as the library answers and calls the change function of the library itself.

import "testing"

// The dark flag is the answer of the library, and a read that the library refuses is an error; an observer that the library
// refuses keeps no receiver, a started observer hands each change of the library to its receiver, and the process holds one
// observer: a second one is refused before the library.
// contract: platform.darwin.appearance-is-the-application-appearance-with-one-observer
func TestTheAppearanceIsTheAnswerOfTheLibraryWithOneObserver(t *testing.T) {
	savedDark, savedObserve, savedReport := native.MainSpApplicationAppearanceIsDark, native.MainSpAppearanceObserve, appearanceReport
	t.Cleanup(func() {
		native.MainSpApplicationAppearanceIsDark, native.MainSpAppearanceObserve, appearanceReport = savedDark, savedObserve, savedReport
	})
	appearanceReport = nil
	known, dark := true, true
	native.MainSpApplicationAppearanceIsDark = func(value *bool) bool {
		*value = dark
		return known
	}
	if got, err := (implementation{}).ApplicationAppearanceDark(); err != nil || !got {
		t.Fatalf("the dark appearance answered %t, %v", got, err)
	}
	known = false
	if _, err := (implementation{}).ApplicationAppearanceDark(); err == nil || err.Error() != "the application appearance is not known (sp_application_appearance_is_dark, see the native error record)" {
		t.Fatalf("an unknown appearance answered %v", err)
	}
	observes := 0
	native.MainSpAppearanceObserve = func() bool {
		observes++
		return observes > 1
	}
	if err := (implementation{}).WatchAppearance(func(bool) {}); err == nil || err.Error() != "the application appearance observer is refused (sp_appearance_observe, see the native error record)" {
		t.Fatalf("a refused observer answered %v", err)
	}
	var changes []bool
	if err := (implementation{}).WatchAppearance(func(dark bool) { changes = append(changes, dark) }); err != nil {
		t.Fatalf("an observer after a refused one answered %v", err)
	}
	goHost_appearance_changed(false)
	goHost_appearance_changed(true)
	if len(changes) != 2 || changes[0] || !changes[1] {
		t.Fatalf("the observer received %v, want [false true]", changes)
	}
	if err := (implementation{}).WatchAppearance(func(bool) {}); err == nil || err.Error() != "the application appearance is already watched" || observes != 2 {
		t.Fatalf("a second observer answered %v after %d observes of the library, want already watched and 2", err, observes)
	}
}
