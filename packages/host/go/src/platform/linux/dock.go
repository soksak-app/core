//go:build linux

package linux

// The system preferred language (host_api_dock.h), the application menu, the main window and the Dock menu. The application menu
// is the GtkMenuBar of a window, and the main window is the active window or the frontmost window of the application
// (window_facts.h); the library reads both on the main thread. Linux has no Dock, so the host installs no Dock menu and its new
// window item is reached through the application menu; the reads of the Dock items return "not implemented on linux"
// (unsupported.go).

import (
	"fmt"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	mainSpPreferredLanguage func() *byte
	mainSpMenuItems         func() *byte
	mainSpMenuSelect        func(window uintptr, menu, title string) *byte
	mainSpAppMainWindow     func() uintptr
)

func init() {
	bind("main_sp_preferred_language", &mainSpPreferredLanguage)
	bind("main_sp_menu_items", &mainSpMenuItems)
	bind("main_sp_menu_select", &mainSpMenuSelect)
	bind("main_sp_app_main_window", &mainSpAppMainWindow)
}

// PreferredLanguage returns the main tag of the system preferred language. The caller decides whether that tag is a language of
// the contract table.
func (implementation) PreferredLanguage() (string, error) {
	tag := mainSpPreferredLanguage()
	if tag == nil {
		return "", nil
	}
	return ownedText(tag), nil
}

// MenuItems returns the application menu of the main window in the host.menu format.
func (implementation) MenuItems() (string, error) {
	return facts(mainSpMenuItems(), "application menu")
}

// MenuSelect performs the item with the title title in the submenu with the title menu of the menu bar of window. The library
// answers a failure in a static text, which the module does not free.
func (implementation) MenuSelect(window platform.Window, menu, title string) error {
	if err := withoutNul("menu title", menu); err != nil {
		return err
	}
	if err := withoutNul("menu item title", title); err != nil {
		return err
	}
	if failure := mainSpMenuSelect(uintptr(window), menu, title); failure != nil {
		return fmt.Errorf("window %d application menu %q item %q: %s", window, menu, title, goString(failure))
	}
	return nil
}

// MainWindow returns the main window of the application, or 0 when the application shows no window.
func (implementation) MainWindow() (platform.Window, error) {
	return platform.Window(mainSpAppMainWindow()), nil
}

// InstallDock installs nothing: Linux has no Dock that holds a menu, so the new window item exists only in the application menu.
func (implementation) InstallDock(func()) error { return nil }
