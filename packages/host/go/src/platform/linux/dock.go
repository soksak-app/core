//go:build linux

package linux

// The system preferred language (host_api_dock.h), the application menu, the main window and the Dock menu. The application menu
// is the GtkMenuBar of a window, and the main window is the active window or the frontmost window of the application
// (window_facts.h); the library reads both on the main thread. The Dock menu of Linux is the list of the actions of the application
// in the launcher of the desktop (launcher.h): the desktop entry of the application identifier lists them, and a launcher runs one
// through the session bus, which the library answers with the new window callback. The application of the launcher actions also
// receives the deep links of the desktop, which the library delivers with the deep link callback (docs/spec/hosts.md#linux-deep-links).

import (
	"errors"
	"fmt"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

var (
	mainSpPreferredLanguage func() *byte
	mainSpMenuItems         func() *byte
	mainSpMenuSelect        func(window uintptr, menu, title string) *byte
	mainSpAppMainWindow     func() uintptr
	installDockMenu         func(identifier, newWindowTitle string) *byte
	mainSpDockItems         func() *byte
	mainSpDockSelect        func(title string) bool
)

// dockNewWindow is the function that the new window action of the launcher calls.
var dockNewWindow func()

// dockOpenLink is the function that receives the address of each deep link of the desktop.
var dockOpenLink func(string)

func init() {
	bind("main_sp_preferred_language", &mainSpPreferredLanguage)
	bind("main_sp_menu_items", &mainSpMenuItems)
	bind("main_sp_menu_select", &mainSpMenuSelect)
	bind("main_sp_app_main_window", &mainSpAppMainWindow)
	bind("installDockMenu", &installDockMenu)
	bind("main_sp_dock_items", &mainSpDockItems)
	bind("main_sp_dock_select", &mainSpDockSelect)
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

// InstallDock installs the launcher actions of the application identifier, whose new window action has the title newWindowTitle and
// calls newWindow, and whose application passes the address of each deep link of the desktop to openLink. Both functions are set
// before the registration, so no action and no link arrives before them.
func (implementation) InstallDock(identifier, newWindowTitle string, newWindow func(), openLink func(string)) error {
	if err := withoutNul("application identifier", identifier); err != nil {
		return err
	}
	if err := withoutNul("new window title", newWindowTitle); err != nil {
		return err
	}
	dockNewWindow, dockOpenLink = newWindow, openLink
	if failure := installDockMenu(identifier, newWindowTitle); failure != nil {
		dockNewWindow, dockOpenLink = nil, nil
		return errors.New(ownedText(failure))
	}
	return nil
}

// dockNewWindowArrived receives the new window action of the launcher (the callback dock_new_window), which the library delivers only
// after the installation, and runs the function of the installation off the main thread.
func dockNewWindowArrived() {
	if dockNewWindow == nil {
		abortArrival("dock_new_window")
	}
	routine.Go("dock-new-window", dockNewWindow)
}

// deepLinkOpened receives the address of a deep link of the desktop (the callback deep_link_opened), which the library delivers only
// after the installation and lends for the call, and passes a copy to the function of the installation on the delivering thread, so
// the links reach it in the order of arrival. The function returns without waiting for the link to run.
func deepLinkOpened(address *byte) {
	if dockOpenLink == nil {
		abortArrival("deep_link_opened")
	}
	dockOpenLink(goString(address))
}

// DockItems returns the titles of the launcher actions in the order of the desktop entry.
func (implementation) DockItems() (string, error) {
	return facts(mainSpDockItems(), "Dock menu")
}

// DockSelect runs the launcher action with the title title, as a launcher runs it.
func (implementation) DockSelect(title string) error {
	if err := withoutNul("Dock menu item title", title); err != nil {
		return err
	}
	if !mainSpDockSelect(title) {
		return fmt.Errorf("Dock menu has no item %q", title)
	}
	return nil
}
