//go:build linux

package linux

// The application menu and the main window of the Go module against the answers of the native library. The library reads the menu
// bar on the main thread, which a Go test does not run, so the test replaces the bound functions with ones that answer as the
// library answers (packages/native/tests/platform/linux/application_menu_test.c checks the library itself): the menu in a text that
// the library allocates, which the module frees, and a failure of a selection in a static text, which the module does not free.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

func TestTheApplicationMenuAndTheMainWindowAreTheAnswersOfTheLibrary(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	savedItems, savedSelect, savedMain := mainSpMenuItems, mainSpMenuSelect, mainSpAppMainWindow
	t.Cleanup(func() { mainSpMenuItems, mainSpMenuSelect, mainSpAppMainWindow = savedItems, savedSelect, savedMain })

	const menu = `[{"title":"View","items":[{"title":"Zoom In","key":"cmd++"}]}]`
	mainSpMenuItems = func() *byte { return strdup(menu) }
	if text, err := (implementation{}).MenuItems(); err != nil || text != menu {
		t.Errorf("the menu answered %q, %v, want %q", text, err, menu)
	}
	mainSpMenuItems = func() *byte { return nil }
	if _, err := (implementation{}).MenuItems(); err == nil {
		t.Error("a menu that the library did not read answered no error")
	}

	missing := append([]byte("menu item is missing"), 0)
	type selection struct {
		window      uintptr
		menu, title string
	}
	var given []selection
	mainSpMenuSelect = func(window uintptr, menu, title string) *byte {
		given = append(given, selection{window, menu, title})
		if title == "Missing" {
			return &missing[0]
		}
		return nil
	}
	if err := (implementation{}).MenuSelect(7, "View", "Zoom In"); err != nil {
		t.Errorf("a performed item answered %v", err)
	}
	want := `window 7 application menu "View" item "Missing": menu item is missing`
	if err := (implementation{}).MenuSelect(7, "View", "Missing"); err == nil || err.Error() != want {
		t.Errorf("a missing item answered %v, want %q", err, want)
	}
	if err := (implementation{}).MenuSelect(7, "View\x00", "Zoom In"); err == nil || err.Error() != "menu title holds a NUL character" {
		t.Errorf("a menu title with a NUL character answered %v", err)
	}
	if err := (implementation{}).MenuSelect(7, "View", "Zoom\x00"); err == nil || err.Error() != "menu item title holds a NUL character" {
		t.Errorf("an item title with a NUL character answered %v", err)
	}
	if len(given) != 2 || given[0] != (selection{7, "View", "Zoom In"}) || given[1] != (selection{7, "View", "Missing"}) {
		t.Errorf("the library received %v, want the two selections without NUL", given)
	}

	mainSpAppMainWindow = func() uintptr { return 42 }
	if window, err := (implementation{}).MainWindow(); err != nil || window != platform.Window(42) {
		t.Errorf("the main window answered %d, %v, want 42", window, err)
	}
	mainSpAppMainWindow = func() uintptr { return 0 }
	if window, err := (implementation{}).MainWindow(); err != nil || window != 0 {
		t.Errorf("an application without a main window answered %d, %v, want 0", window, err)
	}
}
