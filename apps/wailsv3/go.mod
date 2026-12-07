module github.com/soksak-app/core/apps/wailsv3

go 1.27.3

require (
	github.com/soksak-app/core/packages/host/go v0.0.0
	github.com/soksak-app/core/packages/host/wailsv3 v0.0.0
)

require (
	github.com/Masterminds/semver/v3 v3.5.0 // indirect
	github.com/adrg/xdg v0.5.3 // indirect
	github.com/coder/websocket v1.8.14 // indirect
	github.com/fsnotify/fsnotify v1.10.1 // indirect
	github.com/go-ole/go-ole v1.3.0 // indirect
	github.com/godbus/dbus/v5 v5.2.2 // indirect
	github.com/mattn/go-colorable v0.1.14 // indirect
	github.com/mattn/go-isatty v0.0.20 // indirect
	github.com/soksak-app/core/packages/sok/go v0.0.0 // indirect
	github.com/soksak-app/core/packages/watch/go v0.0.0 // indirect
	github.com/wailsapp/wails/v3 v3.1.0 // indirect
	golang.org/x/sys v0.46.0 // indirect
)

// The fork release v3.1.0-soksak.6 is built on tag v3.1.0 and adds what
// v3.1.0 lacks. On macOS it runs no Go code on the main thread, rejects
// callbacks from retired windows while preserving window event routing,
// gives a window and its web view the size that it was asked for, lets
// the application decide the show of a window and its activation at
// launch, accepts the first mouse when asked, shows the files of every
// extension of an open panel filter, calls no AppKit method that macOS
// 12 deprecated, and builds every cgo package for one macOS minimum.
// Pages evaluate an event only while they listen to it, and a transport
// error is recorded once. On Windows it passes a handle as the integer
// that it is, copies memory of the system without a Go pointer to it,
// frees the branding string and sends single instance data with its
// exact byte count, lets the application decide the show of a window, and
// gives the WebView2 of each window to the application when the window sets
// it up and before it closes it, which the host needs to show a window
// without taking the front and to own its web view. The tests of the fork
// build and leave no application behind. The replacement is removed when a Wails release
// carries these changes.
replace github.com/wailsapp/wails/v3 => github.com/min-0-max/wails/v3 v3.1.0-soksak.2
