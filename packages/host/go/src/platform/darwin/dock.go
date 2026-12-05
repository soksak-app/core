//go:build darwin

package darwin

import (
	"errors"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// dockNewWindow is the function that the new window item of the Dock menu calls.
var dockNewWindow func()

func goHost_dock_new_window() { routine.Go("dock-new-window", dockNewWindow) }

// dockOpenLink is the function of the installation that receives the address of a deep link that the library delivers. The library
// of macOS delivers none, because the framework receives the deep links (docs/spec/hosts.md#linux-deep-links).
var dockOpenLink func(string)

// goHost_deep_link_opened passes a copy of the lent address to the function of the installation on the delivering thread, so the
// links reach it in the order of arrival. The function returns without waiting for the link to run.
func goHost_deep_link_opened(address *byte) {
	dockOpenLink(native.GoString(address))
}

// InstallDock registers the Dock menu of the bundle that runs, which the system knows by its identifier, with the new window item
// of the title newWindowTitle.
func (implementation) InstallDock(identifier, newWindowTitle string, newWindow func(), openLink func(string)) error {
	text, title := native.CString(identifier), native.CString(newWindowTitle)
	defer native.Free(unsafe.Pointer(text))
	defer native.Free(unsafe.Pointer(title))
	dockNewWindow, dockOpenLink = newWindow, openLink
	if failure := native.InstallDockMenu(text, title); failure != nil {
		defer native.Free(unsafe.Pointer(failure))
		return errors.New(native.GoString(failure))
	}
	return nil
}

func (implementation) DockItems() (string, error) {
	return facts(native.MainSpDockItems(), "Dock menu")
}

func (implementation) MenuItems() (string, error) {
	return facts(native.MainSpMenuItems(), "application menu")
}

// PreferredLanguage returns the main tag of the system preferred language (sp_preferred_language of
// window_facts.h). The caller decides whether that tag is a language of the contract table.
func (implementation) PreferredLanguage() (string, error) {
	tag := native.MainSpPreferredLanguage()
	defer native.Free(unsafe.Pointer(tag))
	return native.GoString(tag), nil
}

func (implementation) MenuSelect(window platform.Window, menu, title string) error {
	menuText, titleText := native.CString(menu), native.CString(title)
	defer native.Free(unsafe.Pointer(menuText))
	defer native.Free(unsafe.Pointer(titleText))
	if failure := native.MainSpMenuSelect(uintptr(window), menuText, titleText); failure != nil {
		return fmt.Errorf("window %d application menu %q item %q: %s", window, menu, title, native.GoString(failure))
	}
	return nil
}

func (implementation) MainWindow() (platform.Window, error) {
	return platform.Window(native.MainSpAppMainWindow()), nil
}

func (implementation) DockSelect(title string) error {
	text := native.CString(title)
	defer native.Free(unsafe.Pointer(text))
	if !native.MainSpDockSelect(text) {
		return fmt.Errorf("Dock menu has no item %q", title)
	}
	return nil
}
