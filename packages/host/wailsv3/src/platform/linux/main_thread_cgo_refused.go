//go:build linux && cgo

package linux

// The Wails application, its framework adapter and the Wails fork build on Linux with CGO_ENABLED=0
// (docs/spec/hosts.md#main-thread-of-the-wails-host), so a build with cgo fails with this reason.
type refusedCgoBuild the_Wails_host_on_Linux_builds_with_CGO_ENABLED_0
