package adapter

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// A window opens with the background that the host read from the stored theme, so a light or non-midnight theme opens with its own colour.
// contract: page.start.window-background-from-stored-theme
func TestAWindowOpensWithTheBackgroundTheHostReadFromTheStoredTheme(t *testing.T) {
	if got := backgroundColor(host.WindowOptions{Background: "#fefefe"}); got != "#fefefe" {
		t.Fatalf("background %q, want the stored theme's #fefefe", got)
	}
}

// A window whose background the host did not read sets no colour, and no colour is substituted for it.
// contract: page.start.window-background-from-stored-theme
func TestAWindowWithoutAStoredBackgroundSetsNoColour(t *testing.T) {
	if got := backgroundColor(host.WindowOptions{}); got != "" {
		t.Fatalf("background %q for a window without a stored background, want none", got)
	}
}
