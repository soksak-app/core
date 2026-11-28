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

// SetBackground accepts only a colour of the form #rrggbb, so the mygo window and the Wails window take the same values. The check is
// the one of the Go host library, which names the value with the text of the Rust host.
// contract: window.background.port-refuses-non-rrggbb
func TestSetBackgroundRefusesAColourThatIsNotHex(t *testing.T) {
	for _, color := range []string{"red", "rgb(1,2,3)", "#fff", "#gg0000", "light-dark(#000000,#ffffff)"} {
		if err := host.CheckHexColour(color); err == nil {
			t.Errorf("background %q was accepted, want a refusal", color)
		}
	}
	if err := host.CheckHexColour("#1a2b3c"); err != nil {
		t.Fatalf("background #1a2b3c was refused: %v", err)
	}
}
