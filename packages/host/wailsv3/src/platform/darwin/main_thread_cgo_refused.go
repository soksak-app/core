//go:build darwin && cgo

package darwin

// The Wails application, its framework adapter and the Wails fork build on darwin with CGO_ENABLED=0
// (docs/spec/hosts.md#main-thread-of-the-wails-host), so a build with cgo fails with this reason.
type refusedCgoBuild the_Wails_host_on_darwin_builds_with_CGO_ENABLED_0
