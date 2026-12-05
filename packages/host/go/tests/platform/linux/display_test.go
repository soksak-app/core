//go:build linux

package linux

// The X11 display check of the Linux module (src/platform/linux/display.go) against the display that GTK opened on the X server of
// the test (docs/spec/hosts.md#x11-display).

import "testing"

// The default display that GTK opened on the X server is an X11 display, so the check passes.
// contract: platform.linux.display-check-passes-on-x11
func TestTheDisplayOfTheXServerPassesTheCheck(t *testing.T) {
	system := current(t)
	var err error
	onMainThread(func() { err = system.CheckDisplay() })
	if err != nil {
		t.Fatal(err)
	}
}
