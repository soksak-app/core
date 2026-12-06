//go:build linux && !(purego && gtk3 && (amd64 || arm64))

package linux

// The Wails framework adapter on Linux runs the purego GTK 3 backend of the Wails fork, whose handoffs the purego replacement
// provides on amd64 and arm64 (main_thread.go), so a build without the tags purego and gtk3 or for another architecture has no
// main-thread protocol and fails with this reason (docs/spec/hosts.md#main-thread-of-the-wails-host).
type refusedBuild the_Wails_host_on_Linux_builds_the_purego_GTK_3_backend_with_the_tags_purego_and_gtk3_on_amd64_or_arm64
