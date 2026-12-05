//go:build linux && !cgo

package linux

// The Wails framework adapter on Linux installs the main-thread functions of the cgo GTK 3 backend of the Wails fork through cgo
// (main_thread.go), so a build without cgo has no worker for the Go code of the host and fails with this reason
// (docs/spec/hosts.md#main-thread-of-the-wails-host).
type refusedBuild the_Wails_host_on_Linux_needs_cgo_because_it_installs_the_main_thread_functions_of_the_Wails_worker_through_cgo
