//go:build darwin

package darwin

// The Dock menu and the application menu of the Go module against the answers of the native library. The library installs and
// selects their items on the main thread, which a test of this package does not run, so the test replaces the bound functions with
// ones that record their calls and answer as the library answers, in texts that the library allocates, which the module frees.

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A title with a NUL byte is refused before the library, because a C text ends at its first NUL.
// contract: platform.darwin.menu-titles-refuse-a-nul
func TestAMenuTitleWithANulIsRefused(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	called := 0
	native.InstallDockMenu = func(*byte, *byte) *byte { called++; return nil }
	native.MainSpMenuSelect = func(uintptr, *byte, *byte) *byte { called++; return nil }
	native.MainSpDockSelect = func(*byte) bool { called++; return true }
	host := implementation{}
	refusals := []struct {
		err  error
		want string
	}{
		{host.InstallDock("app.soksak", "New\x00Window", func() {}, func(string) {}), "new window title contains a NUL byte"},
		{host.InstallDock("app\x00soksak", "New Window", func() {}, func(string) {}), "Dock identifier contains a NUL byte"},
		{host.MenuSelect(platform.Window(1), "File\x00", "New Window"), "menu title contains a NUL byte"},
		{host.MenuSelect(platform.Window(1), "File", "New\x00Window"), "menu item title contains a NUL byte"},
		{host.DockSelect("New\x00Window"), "Dock menu item title contains a NUL byte"},
	}
	for _, refusal := range refusals {
		if refusal.err == nil || refusal.err.Error() != refusal.want {
			t.Errorf("a title with a NUL byte answered %v, want %q", refusal.err, refusal.want)
		}
	}
	if called != 0 {
		t.Errorf("the library received %d calls with a title with a NUL byte", called)
	}
}

// The module installs the Dock menu with its titles, runs the new window function and the link function of the installation when
// the library calls back, and answers the items, the selections, the main window and the preferred language of the library.
// contract: platform.darwin.dock-and-menu-go-through-the-library
func TestTheDockAndTheMenuGoThroughTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var installed []string
	refusal := ""
	native.InstallDockMenu = func(identifier, title *byte) *byte {
		installed = append(installed, native.GoString(identifier), native.GoString(title))
		if refusal == "" {
			return nil
		}
		return native.CString(refusal)
	}
	opened := make(chan struct{}, 1)
	var links []string
	host := implementation{}
	if err := host.InstallDock("app.soksak", "New Window", func() { opened <- struct{}{} }, func(link string) {
		links = append(links, link)
	}); err != nil {
		t.Fatalf("an accepted installation answered %v", err)
	}
	goHost_dock_new_window()
	<-opened
	link := native.CString("soksak://open")
	goHost_deep_link_opened(link)
	native.Free(unsafe.Pointer(link))
	if len(links) != 1 || links[0] != "soksak://open" {
		t.Errorf("the link function received %q, want the opened link", links)
	}
	refusal = "the application has no delegate"
	if err := host.InstallDock("app.soksak", "New Window", func() {}, func(string) {}); err == nil || err.Error() != refusal {
		t.Errorf("a refused installation answered %v", err)
	}
	if len(installed) != 4 || installed[0] != "app.soksak" || installed[1] != "New Window" {
		t.Errorf("the library received %q, want the identifier and the title", installed)
	}

	native.MainSpDockItems = func() *byte { return native.CString(`["New Window"]`) }
	native.MainSpMenuItems = func() *byte { return nil }
	if items, err := host.DockItems(); err != nil || items != `["New Window"]` {
		t.Errorf("the Dock items answered %q and %v", items, err)
	}
	if _, err := host.MenuItems(); err == nil || err.Error() != "application menu: the window is gone" {
		t.Errorf("a menu without an answer answered %v", err)
	}
	native.MainSpPreferredLanguage = func() *byte { return native.CString("ko") }
	if language, err := host.PreferredLanguage(); err != nil || language != "ko" {
		t.Errorf("the preferred language answered %q and %v", language, err)
	}
	native.MainSpAppMainWindow = func() uintptr { return 9 }
	if window, err := host.MainWindow(); err != nil || window != platform.Window(9) {
		t.Errorf("the main window answered %v and %v", window, err)
	}
	// The library answers a refusal of a selection in a static text, which the module does not free.
	missing := native.CString("menu item is missing")
	t.Cleanup(func() { saved.Free(unsafe.Pointer(missing)) })
	native.MainSpMenuSelect = func(window uintptr, menu, title *byte) *byte {
		if native.GoString(title) == "Missing" {
			return missing
		}
		return nil
	}
	if err := host.MenuSelect(platform.Window(3), "File", "New Window"); err != nil {
		t.Errorf("a performed menu item answered %v", err)
	}
	if err := host.MenuSelect(platform.Window(3), "File", "Missing"); err == nil ||
		err.Error() != `window 3 application menu "File" item "Missing": menu item is missing` {
		t.Errorf("a missing menu item answered %v", err)
	}
	native.MainSpDockSelect = func(title *byte) bool { return native.GoString(title) == "New Window" }
	if err := host.DockSelect("New Window"); err != nil {
		t.Errorf("a performed Dock item answered %v", err)
	}
	if err := host.DockSelect("Missing"); err == nil || err.Error() != `Dock menu has no item "Missing"` {
		t.Errorf("a missing Dock item answered %v", err)
	}
}
