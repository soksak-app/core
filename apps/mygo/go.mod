module github.com/soksak-app/core/apps/mygo

go 1.27.3

require (
	github.com/egoist/mygo v0.7.4
	github.com/soksak-app/core/packages/host/go v0.0.0
	github.com/soksak-app/core/packages/host/mygo v0.0.0
	github.com/soksak-app/core/packages/workbench-mygo v0.0.0
)

require (
	github.com/Masterminds/semver/v3 v3.5.0 // indirect
	github.com/ebitengine/purego v0.11.1 // indirect
	github.com/fsnotify/fsnotify v1.10.1 // indirect
	github.com/go-text/typesetting v0.3.5 // indirect
	github.com/google/jsonschema-go v0.4.3 // indirect
	github.com/modelcontextprotocol/go-sdk v1.8.0 // indirect
	github.com/segmentio/asm v1.1.3 // indirect
	github.com/segmentio/encoding v0.5.4 // indirect
	github.com/soksak-app/core/packages/sok/go v0.0.0 // indirect
	github.com/tidwall/gjson v1.20.5 // indirect
	github.com/tidwall/match v1.1.1 // indirect
	github.com/tidwall/pretty v1.3.0 // indirect
	github.com/tidwall/sjson v1.2.11 // indirect
	github.com/yosida95/uritemplate/v3 v3.0.2 // indirect
	go.yaml.in/yaml/v3 v3.0.4 // indirect
	golang.org/x/image v0.46.0 // indirect
	golang.org/x/net v0.59.0 // indirect
	golang.org/x/oauth2 v0.35.0 // indirect
	golang.org/x/sync v0.24.0 // indirect
	golang.org/x/sys v0.48.0 // indirect
	golang.org/x/text v0.43.0 // indirect
	golang.org/x/time v0.15.0 // indirect
)

// The replacement runs no Go code on the main thread, reports the presentation
// of a frame, lets the application own its activation, its signals and the
// notification center delegate, draws while a window is occluded, and builds
// a frame that an open transaction of the application keeps from a drawable
// to draw it after the commit, declares the cursor of its content as a
// cursor rect so that a cursor that a page sets later yields to it, and
// gives each element of its element tree its text content. On Linux it
// binds each GTK, GDK, WebKitGTK and JavaScriptCore call with
// RegisterFuncHandoff of the purego replacement and runs its loop through the
// run loop that the application installs (linux-main-thread-handoff), holds a
// GtkWidget of the application as the native view of a window in the overlay
// under the drawing area (linux-native-view), and draws the frames that a
// hidden or minimized window asks for with DrawWhileOccluded from a GLib
// timeout of one refresh interval (linux-occluded-frames); upstream mygo
// returns errors.ErrUnsupported for a native view on Linux and draws no frame
// of a window out of sight there. Each patch branch is removed when a mygo
// release carries its change.
replace github.com/egoist/mygo => github.com/min-0-max/mygo v0.7.4-244-g4abb83d-soksak.33.0.20261206042015-105eba4af63f

// The replacement adds two hooks to purego: a callback that C enters
// calls an installed function in place of crosscall2, and a call of a
// function registered with RegisterFuncHandoff calls an installed
// function in place of syscallX. The mygo fork binds its Linux toolkit
// calls with RegisterFuncHandoff, and the host installs the main-thread
// protocol of the native library as the hooks, so that on Linux no Go
// code runs on a thread that JavaScriptCore suspends for a collection.
// Upstream purego offers no hook at these entries, so the replacement
// is permanent; it is revisited when purego offers such hooks or
// WebKitGTK installs its suspend handler with SA_ONSTACK.
replace github.com/ebitengine/purego => github.com/min-0-max/purego v0.11.1-soksak.2

replace github.com/soksak-app/core/packages/host/go => ../../packages/host/go

replace github.com/soksak-app/core/packages/host/mygo => ../../packages/host/mygo

replace github.com/soksak-app/core/packages/workbench-mygo => ../../packages/workbench-mygo

replace github.com/soksak-app/core/packages/sok/go => ../../packages/sok/go
