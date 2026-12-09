//go:build darwin && !purego

package darwin

// The Wails framework adapter on darwin runs the purego backend of the Wails fork, whose handoffs the purego replacement provides
// (main_thread.go), so a build without the tag purego has no main-thread protocol and fails with this reason
// (docs/spec/hosts.md#main-thread-of-the-wails-host).
type refusedBuild the_Wails_host_on_darwin_builds_the_purego_backend_with_the_tag_purego
