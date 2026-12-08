module github.com/soksak-app/core/packages/host/go

go 1.27.3

require (
	github.com/Microsoft/go-winio v0.6.2
	github.com/ebitengine/purego v0.11.1
	github.com/pierrec/lz4/v4 v4.1.22
	github.com/soksak-app/core/packages/sok/go v0.0.0
	github.com/soksak-app/core/packages/watch/go v0.0.0
	github.com/wailsapp/go-webview2 v1.0.23
	golang.org/x/sys v0.46.0
)

require (
	github.com/Masterminds/semver/v3 v3.5.0 // indirect
	github.com/fsnotify/fsnotify v1.10.1 // indirect
)

replace github.com/fsnotify/fsnotify => github.com/min-0-max/fsnotify v1.10.1-soksak.3
