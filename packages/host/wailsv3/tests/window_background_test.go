package adapter_test

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
)

// A Wails window without a stored background sets no colour, so no colour is substituted for the host's read.
// contract: page.start.window-background-from-stored-theme
func TestAWailsWindowWithoutAStoredBackgroundSetsNoColour(t *testing.T) {
	got, err := adapter.WindowBackground(host.WindowOptions{})
	if err != nil {
		t.Fatalf("WindowBackground: %v", err)
	}
	if got != (application.RGBA{}) {
		t.Fatalf("background %+v for a window without a stored background, want none", got)
	}
}

// A Wails window opens with the background that the host read from the stored theme.
// contract: page.start.window-background-from-stored-theme
func TestAWailsWindowOpensWithTheStoredBackground(t *testing.T) {
	got, err := adapter.WindowBackground(host.WindowOptions{Background: "#1a2b3c"})
	if err != nil {
		t.Fatalf("WindowBackground: %v", err)
	}
	if want := application.NewRGB(0x1a, 0x2b, 0x3c); got != want {
		t.Fatalf("background %+v, want the stored theme's %+v", got, want)
	}
}

// A stored background that is not #rrggbb is an error, and no colour is substituted for it.
// contract: page.start.window-background-from-stored-theme
func TestAWailsWindowRefusesAStoredBackgroundThatIsNotHex(t *testing.T) {
	if _, err := adapter.WindowBackground(host.WindowOptions{Background: "red"}); err == nil {
		t.Fatal("background red was accepted, want an error")
	}
}
