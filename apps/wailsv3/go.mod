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
// frees the branding string, sends single instance data with its exact
// byte count, lets the application decide the show of a window and
// gives the WebView2 of a window to the application. In the purego GTK
// 3 backend on Linux it binds the toolkit calls with
// RegisterFuncHandoff of the purego replacement, runs its loop through
// the run loop that the application installs, counts the worker that
// the application names as its main thread and removes the C worker of
// the cgo backend. The tests of the fork build and leave no application
// behind. The replacement stays while Wails runs Go code in GTK
// handlers on the main thread and holds the macOS and Windows changes
// above; it is revisited at each Wails release, and each patch branch
// is removed when that release carries its change.
// While F1798-420-3 is developed, the forks are the local worktrees beside this one; a tag of each fork replaces them after the
// local build proves it.
replace github.com/wailsapp/wails/v3 => ../../../wails-no-cgo-darwin-F1798-420-3/v3

// The replacement adds two hooks to purego: a callback that C enters
// calls an installed function in place of crosscall2, and a call of a
// function registered with RegisterFuncHandoff calls an installed
// function in place of syscallX. The host installs the main-thread
// protocol of the native library as the hooks, so that on Linux no Go
// code runs on a thread that JavaScriptCore suspends for a collection.
// Upstream purego offers no hook at these entries, so the replacement
// is permanent; it is revisited when purego offers such hooks or
// WebKitGTK installs its suspend handler with SA_ONSTACK.
replace github.com/ebitengine/purego => ../../../purego-no-cgo-darwin-F1798-420-3
