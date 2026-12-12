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
	github.com/Microsoft/go-winio v0.6.2 // indirect
	github.com/ebitengine/purego v0.11.1 // indirect
	github.com/fsnotify/fsnotify v1.10.1 // indirect
	github.com/go-text/typesetting v0.3.5 // indirect
	github.com/google/jsonschema-go v0.4.3 // indirect
	github.com/modelcontextprotocol/go-sdk v1.8.0 // indirect
	github.com/pierrec/lz4/v4 v4.1.22 // indirect
	github.com/segmentio/asm v1.1.3 // indirect
	github.com/segmentio/encoding v0.5.4 // indirect
	github.com/soksak-app/core/packages/sok/go v0.0.0 // indirect
	github.com/soksak-app/core/packages/watch/go v0.0.0 // indirect
	github.com/tetratelabs/wazero v1.12.0 // indirect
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
// gives each element of its element tree its text content; on Windows it lets
// the application decide the show of a window and holds the native view of a
// window, which the host needs to show and to place its views; on Windows it
// draws the frames of a hidden window and sets the height of a hidden title
// bar after the window was created.
replace github.com/egoist/mygo => github.com/min-0-max/mygo v0.7.4-244-g4abb83d-soksak.41

replace github.com/soksak-app/core/packages/host/go => ../../packages/host/go

replace github.com/soksak-app/core/packages/host/mygo => ../../packages/host/mygo

replace github.com/soksak-app/core/packages/workbench-mygo => ../../packages/workbench-mygo

replace github.com/soksak-app/core/packages/sok/go => ../../packages/sok/go

replace github.com/soksak-app/core/packages/watch/go => ../../packages/watch/go

// mygo calls purego.RegisterFuncHandoff on Linux, which only the soksak fork of purego has; the
// replace of the mygo module does not reach a module that requires it, so each module states it.
replace github.com/ebitengine/purego => github.com/min-0-max/purego v0.11.1-soksak.2
