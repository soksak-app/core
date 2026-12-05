//go:build darwin

package darwin

// The Dock menu of the mygo host. The application delegate of mygo answers the Dock menu request (applicationDockMenu:), so the
// registration of dock_menu.m would fail, and the darwin layer gives the native function installDockMenu of the host platform
// operation InstallDock the menu of the mygo Dock API (docs/operations/private-native-apis.md#mygo-host).

import (
	"unicode/utf8"

	"github.com/egoist/mygo"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
)

// installDockMenu sets the Dock menu of mygo, whose new window item has the title that the host passes from its menu table and runs
// newWindow, the callback dock_new_window of the host. The system knows the Dock menu by the bundle that runs, so the identifier is
// not read. A title that is empty or not UTF-8 is refused with an error text in native memory, which the caller frees, as
// installDockMenu of the native library answers it.
func installDockMenu(functions abi.NativeFunctions, newWindow func()) func(identifier, newWindowTitle *byte) *byte {
	return func(_, newWindowTitle *byte) *byte {
		title := functions.GoString(newWindowTitle)
		if title == "" || !utf8.ValidString(title) {
			return functions.CString("the new window item has no title that is UTF-8 text")
		}
		mygo.App.Dock.SetMenu(mygo.NewMenu([]*mygo.MenuItem{
			{Label: title, Click: func(*mygo.MenuItem, *mygo.Window) { newWindow() }},
		}))
		return nil
	}
}
