// The candidate runs of the Go file watch with the fork of fsnotify (docs/spec/file-watch.md#backends); go.mod judges upstream.
module github.com/soksak-app/core/packages/watch/candidates/go

go 1.27.3

require (
	github.com/fsnotify/fsnotify v1.10.1
	github.com/soksak-app/core/packages/watch/go v0.0.0
)

require golang.org/x/sys v0.13.0 // indirect

replace github.com/soksak-app/core/packages/watch/go => ../../go

replace github.com/fsnotify/fsnotify => github.com/min-0-max/fsnotify v1.10.1-soksak.1
