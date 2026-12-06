//go:build linux

package linux

// The application appearance of the Linux module (src/platform/linux/application_appearance.go) against the Settings portal of the
// session bus of the display session.

import (
	"os/exec"
	"strings"
	"testing"
)

// portalColorScheme reads the color scheme of the Settings portal with gdbus, the D-Bus tool of GLib: 1 is dark.
func portalColorScheme(t *testing.T) string {
	t.Helper()
	output, err := exec.Command("gdbus", "call", "--session", "--dest", "org.freedesktop.portal.Desktop", "--object-path",
		"/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.Settings.ReadOne", "org.freedesktop.appearance",
		"color-scheme").Output()
	if err != nil {
		t.Fatalf("gdbus did not read the color scheme of the Settings portal: %v", err)
	}
	return strings.TrimSpace(string(output))
}

// The dark flag is the color scheme of the Settings portal, and the process holds one observer: an observer that starts while
// another one runs is refused.
// contract: platform.linux.appearance-is-the-portal-scheme-with-one-observer
func TestTheAppearanceIsTheSchemeOfThePortalAndHasOneObserver(t *testing.T) {
	system := current(t)
	dark, err := system.ApplicationAppearanceDark()
	if err != nil {
		t.Fatal(err)
	}
	scheme := portalColorScheme(t)
	if want := scheme == "(<<uint32 1>>,)"; dark != want {
		t.Fatalf("the appearance is dark %t, while the Settings portal answers %s", dark, scheme)
	}
	if err := system.WatchAppearance(func(bool) {}); err != nil {
		t.Fatal(err)
	}
	if err := system.WatchAppearance(func(bool) {}); err == nil || err.Error() != "the application appearance is already watched" {
		t.Fatalf("a second observer answered %v", err)
	}
}
