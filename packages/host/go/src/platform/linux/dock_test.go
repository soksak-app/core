//go:build linux

package linux

// The application menu and the main window of the Go module against the answers of the native library. The library reads the menu
// bar on the main thread, which a Go test does not run, so the test replaces the bound functions with ones that answer as the
// library answers (packages/native/tests/platform/linux/application_menu_test.c checks the library itself): the menu in a text that
// the library allocates, which the module frees, and a failure of a selection in a static text, which the module does not free.

import (
	"fmt"
	"runtime"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.linux.menu-and-main-window-go-through-the-library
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

// newWindowTitle is the title of the new window action that the test passes, as the host passes the title of its menu table.
const newWindowTitle = "Open a Window"

// The launcher actions, the Dock menu of Linux, against the answers of the library (packages/native/tests/platform/linux/launcher_test.c
// checks the library itself): the installation passes the application identifier and the title of the new window action and returns
// the failure text of the library, the
// new window callback of the library runs the function of the installation, the items are the JSON of the library, and a selection
// that the library refuses names the title.
// contract: platform.linux.launcher-actions-and-deep-links-go-through-the-library
func TestTheLauncherActionsAreTheAnswersOfTheLibrary(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	savedInstall, savedItems, savedSelect, savedNewWindow, savedOpenLink := installDockMenu, mainSpDockItems, mainSpDockSelect, dockNewWindow, dockOpenLink
	t.Cleanup(func() {
		installDockMenu, mainSpDockItems, mainSpDockSelect, dockNewWindow, dockOpenLink = savedInstall, savedItems, savedSelect, savedNewWindow, savedOpenLink
	})

	var installations []string
	failure := "the application app.soksak.test is not registered on the session bus: refused"
	installDockMenu = func(identifier, title string) *byte {
		installations = append(installations, identifier+" "+title)
		return strdup(failure)
	}
	if err := (implementation{}).InstallDock("app.soksak.test", newWindowTitle, func() {}, func(string) {}); err == nil || err.Error() != failure {
		t.Errorf("a refused installation answered %v, want %q", err, failure)
	}
	installDockMenu = func(identifier, title string) *byte {
		installations = append(installations, identifier+" "+title)
		return nil
	}
	opened := make(chan struct{}, 1)
	if err := (implementation{}).InstallDock("app.soksak.test", newWindowTitle, func() { opened <- struct{}{} }, func(string) {}); err != nil {
		t.Errorf("an accepted installation answered %v", err)
	}
	if err := (implementation{}).InstallDock("app.soksak\x00", newWindowTitle, func() {}, func(string) {}); err == nil || err.Error() != "application identifier holds a NUL character" {
		t.Errorf("an identifier with a NUL character answered %v", err)
	}
	if err := (implementation{}).InstallDock("app.soksak.test", "Open\x00", func() {}, func(string) {}); err == nil || err.Error() != "new window title holds a NUL character" {
		t.Errorf("a title with a NUL character answered %v", err)
	}
	want := "app.soksak.test " + newWindowTitle
	if len(installations) != 2 || installations[0] != want || installations[1] != want {
		t.Errorf("the library received %q, want two installations of %q", installations, want)
	}
	dockNewWindowArrived()
	<-opened

	items := `["` + newWindowTitle + `"]`
	mainSpDockItems = func() *byte { return strdup(items) }
	if text, err := (implementation{}).DockItems(); err != nil || text != items {
		t.Errorf("the items answered %q, %v, want %q", text, err, items)
	}
	mainSpDockItems = func() *byte { return nil }
	if _, err := (implementation{}).DockItems(); err == nil {
		t.Error("items that the library did not read answered no error")
	}

	var titles []string
	mainSpDockSelect = func(title string) bool {
		titles = append(titles, title)
		return title == newWindowTitle
	}
	if err := (implementation{}).DockSelect(newWindowTitle); err != nil {
		t.Errorf("a selected action answered %v", err)
	}
	if err := (implementation{}).DockSelect("Missing"); err == nil || err.Error() != `Dock menu has no item "Missing"` {
		t.Errorf("a title without an action answered %v", err)
	}
	if err := (implementation{}).DockSelect("New\x00"); err == nil || err.Error() != "Dock menu item title holds a NUL character" {
		t.Errorf("a title with a NUL character answered %v", err)
	}
	if len(titles) != 2 || titles[0] != newWindowTitle || titles[1] != "Missing" {
		t.Errorf("the library received %q, want the two titles without NUL", titles)
	}
}

// The deep links of the desktop reach the application of the launcher actions (docs/spec/hosts.md#linux-deep-links): the deep link
// callback of the library passes each address to the function of the installation in the order of arrival, and a refused
// installation keeps no function. The library lends each address for the call, so the module copies it before the call returns.
// One processor runs the goroutines of the test, so a handoff that starts one goroutine per link runs the last link first.
// contract: platform.linux.launcher-actions-and-deep-links-go-through-the-library
func TestTheDeepLinksOfTheLauncherReachTheFunctionOfTheInstallation(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	savedInstall, savedNewWindow, savedOpenLink := installDockMenu, dockNewWindow, dockOpenLink
	t.Cleanup(func() { installDockMenu, dockNewWindow, dockOpenLink = savedInstall, savedNewWindow, savedOpenLink })
	defer runtime.GOMAXPROCS(runtime.GOMAXPROCS(1))

	installDockMenu = func(string, string) *byte { return strdup("refused") }
	if err := (implementation{}).InstallDock("app.soksak.test", newWindowTitle, func() {}, func(string) {}); err == nil || dockOpenLink != nil {
		t.Errorf("a refused installation answered %v and kept the deep link function", err)
	}
	installDockMenu = func(string, string) *byte { return nil }
	addresses := []string{"soksak://core/open?path=%2Ftmp&name=a+b", "soksak://plugin.example/run"}
	for index := range 62 {
		addresses = append(addresses, fmt.Sprintf("soksak://core/open?index=%d", index))
	}
	received := make(chan string, len(addresses))
	if err := (implementation{}).InstallDock("app.soksak.test", newWindowTitle, func() {}, func(address string) { received <- address }); err != nil {
		t.Fatal(err)
	}
	for _, address := range addresses {
		lent := strdup(address)
		deepLinkOpened(lent)
		free(unsafe.Pointer(lent))
	}
	for index, want := range addresses {
		if got := <-received; got != want {
			t.Fatalf("link %d of the deep link function is %q, want %q", index, got, want)
		}
	}
}
