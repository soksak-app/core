//go:build darwin

package darwin

// The Dock menu of the mygo host. The application delegate of mygo answers the Dock menu request (applicationDockMenu:), so the
// registration of dock_menu.m would fail, and the darwin layer gives the native function installDockMenu of the host platform
// operation InstallDock the menu of the mygo Dock API (docs/operations/private-native-apis.md#mygo-host).

import "github.com/egoist/mygo"

// dockNewWindowTitle is the title of the new window item of the Dock menu.
const dockNewWindowTitle = "새 창"

// installDockMenu sets the Dock menu of mygo, whose new window item runs newWindow, the callback dock_new_window of the host. The
// system knows the Dock menu by the bundle that runs, so the identifier is not read.
func installDockMenu(newWindow func()) func(identifier *byte) *byte {
	return func(*byte) *byte {
		mygo.App.Dock.SetMenu(mygo.NewMenu([]*mygo.MenuItem{
			{Label: dockNewWindowTitle, Click: func(*mygo.MenuItem, *mygo.Window) { newWindow() }},
		}))
		return nil
	}
}
